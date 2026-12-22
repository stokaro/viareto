//! Files that the user names.

use std::fs;
use std::io::{self, Read as _};
use std::path::Path;

use viareto_core::ports::{Files, PortError};

/// The files of this computer.
#[derive(Clone, Copy, Debug, Default)]
pub struct Disk;

impl Files for Disk {
    fn read(&self, path: &Path, most: usize) -> Result<Vec<u8>, PortError> {
        // A pipe or a device could keep the program waiting for ever.
        if !fs::metadata(path).map_err(in_words)?.is_file() {
            return Err(PortError::new("this is not a file"));
        }
        let file = fs::File::open(path).map_err(in_words)?;
        let mut content = Vec::new();
        let limit = u64::try_from(most).unwrap_or(u64::MAX).saturating_add(1);
        file.take(limit)
            .read_to_end(&mut content)
            .map_err(in_words)?;
        Ok(content)
    }

    /// The file is written in place. A second file beside it would need the
    /// system's permission for the whole folder, and the user has chosen this
    /// file only.
    fn write(&self, path: &Path, content: &[u8]) -> Result<(), PortError> {
        fs::write(path, content).map_err(in_words)
    }
}

#[expect(
    clippy::needless_pass_by_value,
    reason = "the callers pass it to map_err"
)]
fn in_words(error: io::Error) -> PortError {
    PortError::new(error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_is_written_and_read_up_to_a_limit() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("rules");
        Disk.write(&path, b"a longer text").unwrap();
        Disk.write(&path, b"0123456789").unwrap();
        assert_eq!(Disk.read(&path, 10).unwrap(), b"0123456789");
        // One byte more than the limit tells the caller that there is more.
        assert_eq!(Disk.read(&path, 4).unwrap(), b"01234");
        assert!(Disk.read(folder.path(), 10).is_err());
        assert!(Disk.read(&folder.path().join("missing"), 10).is_err());
        assert!(Disk.write(&folder.path().join("no/folder"), b"").is_err());
    }

    #[test]
    #[cfg(unix)]
    fn a_device_is_refused() {
        let error = Disk.read(Path::new("/dev/zero"), 10).unwrap_err();
        assert_eq!(error.to_string(), "this is not a file");
    }
}
