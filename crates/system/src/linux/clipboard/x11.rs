//! The clipboard of an X server, by the rules for selections in
//! <https://x.org/releases/current/doc/xorg-docs/icccm/icccm.html>.

use std::error::Error;
use std::thread;
use std::time::{Duration, Instant};

use x11rb::connection::{Connection as _, RequestConnection as _};
use x11rb::protocol::Event;
use x11rb::protocol::xproto::{
    Atom, AtomEnum, ConnectionExt as _, CreateWindowAux, EventMask, PropMode, Property,
    SELECTION_NOTIFY_EVENT, SelectionNotifyEvent, SelectionRequestEvent, Window, WindowClass,
};
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as _;
use x11rb::{COPY_DEPTH_FROM_PARENT, COPY_FROM_PARENT, CURRENT_TIME, NONE};

use super::{MOST_TEXT, NO_ANSWER, PATIENCE, as_text};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

x11rb::atom_manager! {
    Names: NamesCookie {
        CLIPBOARD,
        INCR,
        TARGETS,
        TIMESTAMP,
        UTF8_STRING,
        PLAIN: b"text/plain;charset=utf-8",
        VIARETO_TEXT,
    }
}

/// A window that nobody sees. The rules want one for either side.
struct Seat {
    connection: RustConnection,
    window: Window,
    names: Names,
}

pub fn text() -> Result<Option<String>> {
    let seat = Seat::new()?;
    // Not every program knows the older name. Some hand out a picture for any
    // name, so the list of what there is comes first.
    let targets = seat.fetch(seat.names.TARGETS)?.map(|list| {
        let (atoms, _) = list.as_chunks();
        atoms.iter().copied().map(Atom::from_ne_bytes).collect()
    });
    let is_there = |target: &Atom| {
        let targets: Option<&Vec<Atom>> = targets.as_ref();
        targets.is_none_or(|targets| targets.contains(target))
    };
    let mut texts = [seat.names.UTF8_STRING, seat.names.PLAIN].into_iter();
    let Some(target) = texts.find(is_there) else {
        return Ok(None);
    };
    Ok(seat.fetch(target)?.and_then(as_text))
}

pub fn set_text(text: &str) -> Result<()> {
    let seat = Seat::new()?;
    let most = seat.connection.maximum_request_bytes().saturating_sub(1024);
    if text.len() > most {
        return Err("the text is too long".into());
    }
    let since = seat.now()?;
    let clipboard = seat.names.CLIPBOARD;
    seat.connection
        .set_selection_owner(seat.window, clipboard, since)?
        .check()?;
    let owner = seat.connection.get_selection_owner(clipboard)?.reply()?;
    if owner.owner != seat.window {
        return Err("another program was faster".into());
    }
    let text = text.as_bytes().to_vec();
    thread::spawn(move || {
        if let Err(error) = seat.serve(&text, since) {
            eprintln!("viareto: a copied text is not there any more: {error}");
        }
    });
    Ok(())
}

impl Seat {
    fn new() -> Result<Seat> {
        let (connection, screen) = x11rb::connect(None)?;
        let names = Names::new(&connection)?.reply()?;
        let window = connection.generate_id()?;
        let root = connection.setup().roots[screen].root;
        connection
            .create_window(
                COPY_DEPTH_FROM_PARENT,
                window,
                root,
                0,
                0,
                1,
                1,
                0,
                WindowClass::INPUT_OUTPUT,
                COPY_FROM_PARENT,
                &CreateWindowAux::new().event_mask(EventMask::PROPERTY_CHANGE),
            )?
            .check()?;
        Ok(Seat {
            connection,
            window,
            names,
        })
    }

    /// The next event that fits, as long as the other program may take.
    fn wait<T>(&self, fits: impl Fn(&Event) -> Option<T>) -> Result<T> {
        let start = Instant::now();
        while start.elapsed() < PATIENCE {
            match self.connection.poll_for_event()? {
                Some(event) => {
                    if let Some(found) = fits(&event) {
                        return Ok(found);
                    }
                }
                None => thread::sleep(Duration::from_millis(1)),
            }
        }
        Err(NO_ANSWER.into())
    }

    /// The time of the server, which it only tells with a change.
    fn now(&self) -> Result<u32> {
        let name = self.names.VIARETO_TEXT;
        self.connection
            .change_property8(PropMode::APPEND, self.window, name, AtomEnum::STRING, &[])?
            .check()?;
        self.wait(|event| match event {
            Event::PropertyNotify(event) if event.atom == name => Some(event.time),
            _ => None,
        })
    }

    /// The content in one form, if the program that has it can give it.
    fn fetch(&self, target: Atom) -> Result<Option<Vec<u8>>> {
        let (clipboard, place) = (self.names.CLIPBOARD, self.names.VIARETO_TEXT);
        self.connection
            .convert_selection(self.window, clipboard, target, place, CURRENT_TIME)?
            .check()?;
        let answer = self.wait(|event| match event {
            Event::SelectionNotify(event) if event.target == target => Some(event.property),
            _ => None,
        })?;
        if answer == NONE {
            return Ok(None);
        }
        let (kind, mut content) = self.take(place)?;
        if kind != self.names.INCR {
            return Ok(Some(content));
        }
        // A long content comes in parts, and an empty one is the end.
        content.clear();
        loop {
            self.wait(|event| match event {
                Event::PropertyNotify(event)
                    if event.atom == place && event.state == Property::NEW_VALUE =>
                {
                    Some(())
                }
                _ => None,
            })?;
            let (_, part) = self.take(place)?;
            if part.is_empty() || content.len() as u64 > MOST_TEXT {
                return Ok(Some(content));
            }
            content.extend(part);
        }
    }

    /// Reads a property and removes it, which asks for the next part.
    fn take(&self, place: Atom) -> Result<(Atom, Vec<u8>)> {
        let most = u32::try_from(MOST_TEXT / 4)?;
        let found = self
            .connection
            .get_property(true, self.window, place, AtomEnum::ANY, 0, most)?
            .reply()?;
        if found.bytes_after > 0 {
            // The server keeps a property that was not read to its end.
            self.connection.delete_property(self.window, place)?;
        }
        Ok((found.type_, found.value))
    }

    /// Hands the text out until somebody copies something else.
    fn serve(&self, text: &[u8], since: u32) -> Result<()> {
        loop {
            match self.connection.wait_for_event()? {
                Event::SelectionRequest(request) => {
                    // A window that is gone does not matter to the others.
                    let _ = self.answer(&request, text, since);
                }
                Event::SelectionClear(_) => return Ok(()),
                _ => {}
            }
        }
    }

    fn answer(&self, request: &SelectionRequestEvent, text: &[u8], since: u32) -> Result<()> {
        let names = &self.names;
        // Very old programs leave the choice of the place to the owner.
        let place = match request.property {
            NONE => request.target,
            place => place,
        };
        let forms = [names.UTF8_STRING, names.PLAIN];
        let window = request.requestor;
        let mode = PropMode::REPLACE;
        let target = request.target;
        let written = if target == names.TARGETS {
            let targets = [names.TARGETS, names.TIMESTAMP, forms[0], forms[1]];
            self.connection
                .change_property32(mode, window, place, AtomEnum::ATOM, &targets)?
        } else if target == names.TIMESTAMP {
            self.connection
                .change_property32(mode, window, place, AtomEnum::INTEGER, &[since])?
        } else if forms.contains(&target) {
            self.connection
                .change_property8(mode, window, place, target, text)?
        } else {
            return self.tell(request, NONE);
        };
        let is_written = written.check().is_ok();
        self.tell(request, if is_written { place } else { NONE })
    }

    fn tell(&self, request: &SelectionRequestEvent, place: Atom) -> Result<()> {
        let answer = SelectionNotifyEvent {
            response_type: SELECTION_NOTIFY_EVENT,
            sequence: 0,
            time: request.time,
            requestor: request.requestor,
            selection: request.selection,
            target: request.target,
            property: place,
        };
        self.connection
            .send_event(false, request.requestor, EventMask::NO_EVENT, answer)?
            .check()?;
        Ok(())
    }
}
