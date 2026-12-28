//! The Pasteboard Manager, the clipboard of macOS without AppKit.
//!
//! Its functions are "not thread safe". Every value of [`Board`] holds one
//! lock of the process for as long as it lives, and a reference takes it to be
//! made and released, so two threads never use them at once.

use std::ffi::c_ulong;
use std::marker::PhantomData;
use std::mem::ManuallyDrop;
use std::ptr::{self, NonNull};
use std::sync::{Mutex, MutexGuard, PoisonError};

use objc2_application_services::{
    Pasteboard, PasteboardFlavorFlags, PasteboardItemID, PasteboardSyncFlags,
};
use objc2_core_foundation::{CFArray, CFData, CFRetained, CFString, CFType};

static USED: Mutex<()> = Mutex::new(());

/// The name of the clipboard.
const CLIPBOARD: &str = "com.apple.pasteboard.clipboard";

/// A reference to a clipboard. It remembers which content it has seen.
pub struct Reference {
    /// Is there until the reference is dropped.
    board: ManuallyDrop<CFRetained<Pasteboard>>,
}

impl Drop for Reference {
    fn drop(&mut self) {
        let _used = lock();
        // SAFETY: nothing uses the field after this.
        unsafe { ManuallyDrop::drop(&mut self.board) };
    }
}

/// A clipboard while this thread uses it.
pub struct Board<'a> {
    board: &'a Pasteboard,
    _used: MutexGuard<'static, ()>,
    _one_thread: PhantomData<*const ()>,
}

/// One of the things on a clipboard.
#[derive(Clone, Copy)]
pub struct Item(PasteboardItemID);

/// A form in which an item is there.
pub struct Form {
    pub name: String,
    /// The system makes it from another form when somebody asks for it.
    pub is_derived: bool,
    flags: PasteboardFlavorFlags,
}

/// Reads an `OSStatus`. The bindings give the number without its sign.
fn checked(status: u32) -> Result<(), String> {
    if status == 0 {
        Ok(())
    } else {
        Err(viareto_core::say!(
            "mac-clipboard-error",
            code = status.cast_signed().to_string()
        ))
    }
}

fn lock() -> MutexGuard<'static, ()> {
    USED.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Reference {
    pub fn clipboard() -> Result<Reference, String> {
        Reference::new(Some(CLIPBOARD))
    }

    /// A new clipboard that nobody else uses.
    #[cfg(test)]
    pub fn unique() -> Reference {
        Reference::new(None).unwrap()
    }

    #[cfg(test)]
    pub fn named(name: &str) -> Reference {
        Reference::new(Some(name)).unwrap()
    }

    fn new(name: Option<&str>) -> Result<Reference, String> {
        let _used = lock();
        let name = name.map(CFString::from_str);
        let mut board = ptr::null_mut();
        // SAFETY: the name is a string or missing, and the function writes
        // one pointer.
        checked(unsafe { Pasteboard::create(name.as_deref(), NonNull::from(&mut board)) })?;
        let board = NonNull::new(board).ok_or(viareto_core::word!("mac-clipboard-none"))?;
        Ok(Reference {
            // SAFETY: the function returns an object that the caller owns.
            board: ManuallyDrop::new(unsafe { CFRetained::from_raw(board) }),
        })
    }

    pub fn use_it(&mut self) -> Board<'_> {
        Board {
            board: &self.board,
            _used: lock(),
            _one_thread: PhantomData,
        }
    }
}

impl Board<'_> {
    /// Looks at the content that is there now, and says whether it is another
    /// one than the last time. A change by this reference is none.
    pub fn has_changed(&self) -> bool {
        // SAFETY: the reference is valid, and the lock is held.
        let flags = unsafe { self.board.synchronize() };
        // The other flag says that this process wrote the content. It may come
        // a moment late, and a copy from Viareto's own windows is one of the
        // user's.
        flags.contains(PasteboardSyncFlags::Modified)
    }

    pub fn items(&self) -> Result<Vec<Item>, String> {
        let mut count: c_ulong = 0;
        // SAFETY: the function writes one number.
        checked(unsafe { self.board.item_count(NonNull::from(&mut count)) })?;
        (1..=count)
            .map(|index| {
                let mut item = ptr::null_mut();
                let index = index
                    .try_into()
                    .map_err(|_| viareto_core::word!("mac-clipboard-many"))?;
                // SAFETY: the function writes one identifier. It is a number
                // of the owner's and is never read through.
                checked(unsafe { self.board.item_identifier(index, NonNull::from(&mut item)) })?;
                Ok(Item(item))
            })
            .collect()
    }

    /// The forms of an item, the one its owner prefers first.
    pub fn forms(&self, item: Item) -> Result<Vec<Form>, String> {
        let mut names = ptr::null();
        // SAFETY: the identifier comes from this clipboard, and the function
        // writes one pointer.
        checked(unsafe {
            self.board
                .copy_item_flavors(item.0, NonNull::from(&mut names))
        })?;
        let names =
            NonNull::new(names.cast_mut()).ok_or(viareto_core::word!("mac-clipboard-no-forms"))?;
        // SAFETY: the function returns an array that the caller owns, and
        // every element is a Core Foundation object.
        let names: CFRetained<CFArray<CFType>> =
            unsafe { CFRetained::cast_unchecked(CFRetained::<CFArray>::from_raw(names)) };
        let forms = names.iter().filter_map(|name| {
            let name = name.downcast_ref::<CFString>()?;
            let mut flags = PasteboardFlavorFlags::NoFlags;
            // SAFETY: as above. The function writes one set of flags.
            let status = unsafe {
                self.board
                    .item_flavor_flags(item.0, name, NonNull::from(&mut flags))
            };
            checked(status).ok()?;
            Some(Form {
                name: name.to_string(),
                is_derived: flags.contains(PasteboardFlavorFlags::SystemTranslated),
                flags,
            })
        });
        Ok(forms.collect())
    }

    /// The content of an item in one form. Its owner may have to make it now.
    pub fn read(&self, item: Item, form: &str) -> Result<Vec<u8>, String> {
        let form = CFString::from_str(form);
        let mut data = ptr::null();
        // SAFETY: the identifier comes from this clipboard, and the function
        // writes one pointer.
        checked(unsafe {
            self.board
                .copy_item_flavor_data(item.0, &form, NonNull::from(&mut data))
        })?;
        let data =
            NonNull::new(data.cast_mut()).ok_or(viareto_core::word!("mac-clipboard-no-content"))?;
        // SAFETY: the function returns an object that the caller owns.
        Ok(unsafe { CFRetained::<CFData>::from_raw(data) }.to_vec())
    }

    /// Replaces everything on the clipboard by one item in these forms.
    pub fn replace(&self, forms: &[(Form, Vec<u8>)]) -> Result<(), String> {
        // SAFETY: the reference is valid, and the lock is held.
        checked(unsafe { self.board.clear() })?;
        // Without this, the owner cannot write.
        // SAFETY: as above.
        unsafe { self.board.synchronize() };
        // The identifier is any number but zero.
        let item = ptr::without_provenance_mut(1);
        let mut result = Ok(());
        for (form, content) in forms {
            // SAFETY: the system copies the name and the content.
            let written = checked(unsafe {
                self.board.put_item_flavor(
                    item,
                    &CFString::from_str(&form.name),
                    Some(&CFData::from_bytes(content)),
                    form.flags,
                )
            });
            // One form less is better than none.
            result = result.and(written);
        }
        result
    }
}

impl Form {
    pub fn new(name: &str) -> Form {
        Form {
            name: name.to_owned(),
            is_derived: false,
            flags: PasteboardFlavorFlags::NoFlags,
        }
    }

    /// The same form for new content. The owner promised it, now it is there.
    pub fn kept(self) -> Form {
        let mut flags = self.flags;
        flags.remove(PasteboardFlavorFlags::Promised);
        Form { flags, ..self }
    }
}
