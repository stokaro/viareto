//! The program that a browser starts for the extension of Viareto.
//!
//! The browser passes the messages of the extension on standard input and
//! output, each with its length before it. It names the extension in the
//! arguments and not a command of this program.
//! <https://developer.chrome.com/docs/extensions/develop/concepts/native-messaging>

use std::io::{self, Read, Write};
use std::process::ExitCode;
use std::sync::mpsc::channel;
use std::time::{Duration, SystemTime};

use viareto_core::held::{Ask, Held, Reply, Verdict, sites};
use viareto_core::history;
use viareto_core::link::Link;
use viareto_core::ports::HeldKeys as _;
use viareto_core::request::{Channel, Request, Source, SourceApp};
use viareto_system::containers::Fetched;
use viareto_system::handover::{self, Question};
use viareto_system::{System, hosts};

use crate::args::Failure;
use crate::configuration;
use crate::opening::{platform, with_router};

/// The browsers allow a megabyte. No link is that long.
const LONGEST: u32 = 1 << 20;

/// Whether a browser has started this program for the extension.
pub fn is_call(arguments: &[String]) -> bool {
    let first = arguments.first().map(String::as_str).unwrap_or_default();
    // Firefox names the file of the host first, and then the extension.
    first.starts_with("chrome-extension://")
        || arguments.get(1).is_some_and(|name| name == hosts::FIREFOX)
}

pub fn serve() -> ExitCode {
    let source = System::default().parent_app();
    let (mut input, mut output) = (io::stdin().lock(), io::stdout().lock());
    let mut fetched = None;
    loop {
        let ask = match read(&mut input) {
            Ok(Some(ask)) => ask,
            Ok(None) => return ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("viareto-cli: {error}");
                return ExitCode::FAILURE;
            }
        };
        let mut say = |reply| write(&mut output, &reply);
        let said = match ask {
            Ask::Container { token } => {
                fetched = fetch(&token);
                say(parcel(fetched.as_ref()))
            }
            Ask::Opened { error } => {
                let noted = fetched.take().map(|it| it.report(error.as_deref()));
                if let Some(Err(error)) = noted {
                    eprintln!("viareto-cli: {error}");
                }
                say(Reply::Done)
            }
            ask => answer(ask, &source, &mut say),
        };
        // The browser has closed the page.
        if said.is_err() {
            return ExitCode::SUCCESS;
        }
    }
}

fn read(input: &mut impl Read) -> io::Result<Option<Ask>> {
    let mut length = [0; 4];
    match input.read_exact(&mut length) {
        Err(error) if error.kind() == io::ErrorKind::UnexpectedEof => return Ok(None),
        result => result?,
    }
    let length = u32::from_ne_bytes(length);
    if length > LONGEST {
        return Err(io::Error::other("the message is too long"));
    }
    let mut message = vec![0; length as usize];
    input.read_exact(&mut message)?;
    Ok(Some(serde_json::from_slice(&message)?))
}

fn write(output: &mut impl Write, reply: &Reply) -> io::Result<()> {
    let text = serde_json::to_vec(reply)?;
    let length = u32::try_from(text.len()).map_err(io::Error::other)?;
    output.write_all(&length.to_ne_bytes())?;
    output.write_all(&text)?;
    output.flush()
}

fn fetch(token: &str) -> Option<Fetched> {
    Fetched::new(&handover::folder().ok()?, token)
}

/// What the extension has to open. A number that nobody has given out comes
/// from a web page, or the parcel has gone back already.
fn parcel(fetched: Option<&Fetched>) -> Reply {
    match fetched.map(|fetched| &fetched.parcel) {
        Some(parcel) => Reply::Open {
            links: parcel.links.clone(),
            container: parcel.container,
            background: parcel.background,
        },
        None => Reply::Failed {
            why: "nothing waits for this number".to_owned(),
        },
    }
}

fn answer(
    ask: Ask,
    source: &Source,
    say: &mut dyn FnMut(Reply) -> io::Result<()>,
) -> io::Result<()> {
    if ask == Ask::Sites {
        let browser = source.app().map(|app| &app.id);
        return say(match configuration::read() {
            Ok(settings) => Reply::Sites {
                sites: sites(&settings.rules, browser),
            },
            Err(_) => Reply::Failed {
                why: "the settings cannot be read".to_owned(),
            },
        });
    }
    if ask.time_left(SystemTime::now()).is_none() {
        return say(Reply::Failed {
            why: "the page does not wait any more".to_owned(),
        });
    }
    let folder = match handover::folder() {
        Ok(folder) => folder,
        Err(error) => {
            return say(Reply::Failed {
                why: error.to_string(),
            });
        }
    };
    let mut said = Ok(());
    let question = Question::new(ask.clone(), source.clone());
    let asked = handover::question(&folder, &question, &mut |reply| {
        let waits = reply == Reply::Wait;
        said = say(reply);
        waits && said.is_ok()
    });
    said?;
    match asked {
        Ok(()) => Ok(()),
        // Without the application the rules decide here.
        Err(error)
            if matches!(
                error.kind(),
                io::ErrorKind::NotFound | io::ErrorKind::ConnectionRefused
            ) =>
        {
            // A browser can take long to start. The page may not lose its
            // patience meanwhile.
            say(Reply::Wait)?;
            say(alone(&ask, source))
        }
        Err(error) => say(Reply::Failed {
            why: error.to_string(),
        }),
    }
}

/// Decides without the application, and opens the link when it belongs
/// elsewhere. Nobody can be asked then.
fn alone(ask: &Ask, source: &Source) -> Reply {
    let failed = |why: String| Reply::Failed { why };
    let (Ask::Link { link, .. } | Ask::Arrived { link, .. }) = ask else {
        return failed("this is no link".to_owned());
    };
    let Some(link) = Link::parse(link).ok().filter(Link::is_web) else {
        return failed("this is no link to a page".to_owned());
    };
    let stay = Reply::Stay {
        link: link.to_string(),
    };
    let (Ask::Link { container, .. }, Source::Known(browser)) = (ask, source) else {
        return stay;
    };
    match open(&link, browser, *container) {
        Ok(verdict) => match verdict {
            Verdict::Stay(link) => Reply::Stay {
                link: link.to_string(),
            },
            Verdict::Leave => Reply::Leave,
        },
        Err(_) => stay,
    }
}

fn open(link: &Link, browser: &SourceApp, container: Option<u32>) -> Result<Verdict, Failure> {
    let settings = configuration::read()?;
    if !settings.links.extension {
        return Ok(Verdict::Stay(link.clone()));
    }
    let (say, verdict) = channel();
    let mut request = Request::new(Channel::Page, vec![link.clone()]);
    request.source = Source::Known(browser.clone());
    let held = Held::new(browser.id.clone(), None, container, move |verdict| {
        let _ = say.send(verdict);
    });
    request.held = Some(held);
    let report = with_router(&settings, platform()?, |router, system| {
        request.keys = system.held();
        let mut report = router.route(&request);
        // The page is where the user is, so it takes the place of the picker.
        drop(request);
        if let Some(question) = report.question.take() {
            question.stay();
        }
        report
    });
    if settings.history.keep && !report.opened.is_empty() {
        let kept = configuration::store()
            .map(|store| history::add(&store, SystemTime::now(), &report.opened));
        if !matches!(kept, Ok(Ok(()))) {
            eprintln!("viareto-cli: the history was not written");
        }
    }
    // Everything has been decided, so the answer is there.
    let verdict = verdict.recv_timeout(Duration::from_secs(1));
    verdict.map_err(|error| Failure::Failed(error.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(words: &[&str]) -> Vec<String> {
        words.iter().map(|word| (*word).to_owned()).collect()
    }

    #[test]
    fn a_browser_is_known_by_its_arguments() {
        assert!(is_call(&words(&["chrome-extension://abc/"])));
        assert!(is_call(&words(&[
            "chrome-extension://abc/",
            "--parent-window=0"
        ])));
        assert!(is_call(&words(&["/home/me/host.json", hosts::FIREFOX])));
        for other in [
            &[][..],
            &["open", "https://a.example/"],
            &["https://chrome-extension.example/"],
            &["rules", "import", "a"],
        ] {
            assert!(!is_call(&words(other)), "{other:?}");
        }
    }

    #[test]
    fn a_message_has_its_length_before_it() {
        let mut bytes = Vec::new();
        write(&mut bytes, &Reply::Leave).unwrap();
        let (length, text) = bytes.split_at(4);
        assert_eq!(length, u32::try_from(text.len()).unwrap().to_ne_bytes());
        assert_eq!(text, br#"{"answer":"leave"}"#);

        let ask = br#"{"ask":"sites"}"#;
        let mut input = u32::try_from(ask.len()).unwrap().to_ne_bytes().to_vec();
        input.extend(ask);
        let mut input = input.as_slice();
        assert_eq!(read(&mut input).unwrap(), Some(Ask::Sites));
        assert_eq!(read(&mut input).unwrap(), None);
        let long = (LONGEST + 1).to_ne_bytes();
        assert!(read(&mut long.as_slice()).is_err());
        assert!(read(&mut [9, 0, 0, 0, b'x'].as_slice()).is_err());
    }
}
