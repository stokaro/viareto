//! A security-scoped bookmark for one folder that the user has chosen.
//! <https://developer.apple.com/documentation/security/accessing-files-from-the-macos-app-sandbox>

use std::io::Cursor;
use std::os::unix::fs::MetadataExt as _;
use std::path::Path;
use std::ptr;
use std::time::UNIX_EPOCH;

use objc2_core_foundation::{
    CFData, CFRetained, CFURL, CFURLBookmarkCreationOptions as Create,
    CFURLBookmarkResolutionOptions as Resolve,
};
use plist::{Dictionary, Value};
use viareto_core::ports::{FolderAccess, FolderGrant, PortError};
use viareto_core::word;

/// What Viareto may do in the folder.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Rights {
    Read,
    Write,
}

/// Marks a grant for reading. Its renewal must not ask for more.
const READ_ONLY: &str = "read-only";

fn denied() -> PortError {
    PortError::new(word!("mac-folder-denied"))
}

// A lookup can resolve to the new occupant of an old path. Record the
// selected directory's file number and creation time before accepting a
// grant. A volume without this information needs a fresh choice.
fn identity(folder: &Path) -> Option<String> {
    let info = std::fs::metadata(folder).ok()?;
    if !info.is_dir() {
        return None;
    }
    let created = info.created().ok()?.duration_since(UNIX_EPOCH).ok()?;
    Some(format!("{}-{}", info.ino(), created.as_nanos()))
}

fn bookmark(url: &CFURL, folder: &Path, rights: Rights) -> Result<FolderGrant, PortError> {
    let failed = || PortError::new(word!("mac-folder-remember"));
    let chosen = identity(folder).ok_or_else(failed)?;
    let options = match rights {
        Rights::Read => Create::WithSecurityScope | Create::SecurityScopeAllowOnlyReadAccess,
        Rights::Write => Create::WithSecurityScope,
    };
    // SAFETY: the URL is live. A null allocator selects the default. No
    // extra properties, relative URL or error are requested. With no
    // relative URL this is an app-scoped bookmark.
    let bytes =
        unsafe { CFURL::new_bookmark_data(None, Some(url), options, None, None, ptr::null_mut()) };
    let mut record = Dictionary::new();
    record.insert("directory".into(), Value::String(chosen));
    record.insert(
        "bookmark".into(),
        Value::Data(bytes.ok_or_else(failed)?.to_vec()),
    );
    if rights == Rights::Read {
        record.insert(READ_ONLY.into(), Value::Boolean(true));
    }
    let mut stored = Vec::new();
    Value::Dictionary(record)
        .to_writer_binary(&mut stored)
        .map_err(|_| failed())?;
    Ok(FolderGrant(stored))
}

pub(crate) fn remember(folder: &Path, rights: Rights) -> Result<FolderGrant, PortError> {
    let url = CFURL::from_directory_path(folder).ok_or_else(denied)?;
    bookmark(&url, folder, rights)
}

struct Scope {
    url: CFRetained<CFURL>,
    renewed: Option<FolderGrant>,
}

impl FolderAccess for Scope {
    fn renewed(&self) -> Option<&FolderGrant> {
        self.renewed.as_ref()
    }
}

impl Drop for Scope {
    fn drop(&mut self) {
        // SAFETY: only a successful start creates a Scope. It keeps this
        // exact URL alive and stops access once, even on an early return.
        unsafe { self.url.stop_accessing_security_scoped_resource() }
    }
}

pub(crate) fn reopen(
    folder: &Path,
    grant: Option<&FolderGrant>,
) -> Result<Box<dyn FolderAccess>, PortError> {
    let grant = grant.ok_or_else(denied)?;
    let stored = Value::from_reader(Cursor::new(&grant.0)).map_err(|_| denied())?;
    let record = stored.as_dictionary().ok_or_else(denied)?;
    let chosen = record
        .get("directory")
        .and_then(Value::as_string)
        .ok_or_else(denied)?;
    let bytes = record
        .get("bookmark")
        .and_then(Value::as_data)
        .ok_or_else(denied)?;
    let rights = match record.contains_key(READ_ONLY) {
        true => Rights::Read,
        false => Rights::Write,
    };
    let data = CFData::from_bytes(bytes);
    let options = Resolve::CFURLBookmarkResolutionWithSecurityScope
        | Resolve::CFURLBookmarkResolutionWithoutUIMask
        | Resolve::CFURLBookmarkResolutionWithoutMountingMask;
    let mut stale = 0;
    // SAFETY: data outlives the call, stale is writable and the remaining
    // arguments select the default allocator and no optional outputs.
    let url = unsafe {
        CFURL::new_by_resolving_bookmark_data(
            None,
            Some(&data),
            options,
            None,
            None,
            &raw mut stale,
            ptr::null_mut(),
        )
    }
    .ok_or_else(denied)?;
    let actual = url.to_file_path().ok_or_else(denied)?;
    // SAFETY: this is the live URL resolved with security scope above.
    if !unsafe { url.start_accessing_security_scoped_resource() } {
        return Err(denied());
    }
    let mut access = Scope { url, renewed: None };
    // A bookmark follows a move. Keep the chosen location, including
    // aliases such as /var for /private/var. Resolving those aliases may
    // itself require access. A moved or replaced folder needs a new choice.
    if actual != folder
        && !matches!(
            (folder.canonicalize(), actual.canonicalize()),
            (Ok(expected), Ok(found)) if expected == found
        )
    {
        return Err(denied());
    }
    if identity(folder).as_deref() != Some(chosen) {
        return Err(denied());
    }
    if stale != 0 {
        access.renewed = Some(bookmark(&access.url, folder, rights)?);
    }
    Ok(Box::new(access))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_grant_for_that_folder_can_open_it() {
        let area = tempfile::tempdir().unwrap();
        let folder = area.path().canonicalize().unwrap();
        assert!(reopen(&folder, None).is_err());
        assert!(reopen(&folder, Some(&FolderGrant(vec![1, 2, 3]))).is_err());
        let grant = remember(&folder, Rights::Write).unwrap();
        let other = folder.join("other");
        std::fs::create_dir(&other).unwrap();
        assert!(reopen(&other, Some(&grant)).is_err());
        {
            let _access = reopen(&folder, Some(&grant)).unwrap();
            std::fs::write(folder.join("viareto.json"), b"{}").unwrap();
        }
        let grant = remember(&other, Rights::Read).unwrap();
        let alias = folder.join("alias");
        std::os::unix::fs::symlink(&other, &alias).unwrap();
        assert!(reopen(&alias, Some(&grant)).is_ok());
        let moved = folder.join("moved");
        std::fs::rename(&other, &moved).unwrap();
        std::fs::create_dir(&other).unwrap();
        assert!(reopen(&other, Some(&grant)).is_err());
        assert!(reopen(&alias, Some(&grant)).is_err());
        assert_eq!(std::fs::read_dir(&other).unwrap().count(), 0);
    }
}
