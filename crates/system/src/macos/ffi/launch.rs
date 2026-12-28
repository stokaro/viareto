//! Starting another instance of an app that runs.
//!
//! The bindings leave these declarations out. They follow
//! `LSOpenDeprecated.h`, `Files.h` and `CFURL.h` of the macOS 27 SDK.
//!
//! - The parameters are packed to two bytes, as the header says. A test checks
//!   the layout.
//! - The system reads the parameters and everything they point to during the
//!   call and keeps nothing. The caller owns it all until the call returns.

use std::ffi::c_void;
use std::path::Path;
use std::ptr;

use objc2_core_foundation::{CFArray, CFString, CFURL};

/// A reference to a file. Only the system knows what is in it.
#[repr(C)]
struct FileReference([u8; 80]);

#[repr(C, packed(2))]
struct Parameters {
    version: isize,
    flags: u32,
    application: *const FileReference,
    context: *mut c_void,
    environment: *const c_void,
    arguments: *const CFArray<CFString>,
    first_event: *mut c_void,
}

/// The app does not get another entry among the recent ones, which the Dock
/// shows with an icon each.
const NOT_IN_RECENTS: u32 = 0x100;
const IN_BACKGROUND: u32 = 0x200;
const NEW_INSTANCE: u32 = 0x8_0000;

#[link(name = "CoreServices", kind = "framework")]
unsafe extern "C" {
    fn LSOpenApplication(parameters: *const Parameters, process: *mut c_void) -> i32;
}

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFURLGetFSRef(url: &CFURL, reference: *mut FileReference) -> u8;
}

/// Starts another instance of an app with these arguments. The answer says
/// nothing about an app that the user has never opened: when they refuse the
/// question of the system, this is a success as well.
pub fn another_instance(
    bundle: &Path,
    arguments: &[String],
    background: bool,
) -> Result<(), String> {
    let missing = || viareto_core::say!("mac-missing-bundle", path = bundle.display().to_string());
    let url = CFURL::from_directory_path(bundle).ok_or_else(missing)?;
    let mut application = FileReference([0; 80]);
    // SAFETY: the reference has the size that the system writes.
    if unsafe { CFURLGetFSRef(&url, &raw mut application) } == 0 {
        return Err(missing());
    }
    let arguments: Vec<_> = arguments
        .iter()
        .map(|argument| CFString::from_str(argument))
        .collect();
    let arguments = CFArray::from_retained_objects(&arguments);
    let parameters = Parameters {
        version: 0,
        flags: NEW_INSTANCE | NOT_IN_RECENTS | if background { IN_BACKGROUND } else { 0 },
        application: &raw const application,
        context: ptr::null_mut(),
        environment: ptr::null(),
        arguments: &raw const *arguments,
        first_event: ptr::null_mut(),
    };
    // SAFETY: the reference and the array live until the call returns, the
    // array holds strings only, and every other pointer may be null.
    match unsafe { LSOpenApplication(&raw const parameters, ptr::null_mut()) } {
        0 => Ok(()),
        status => Err(viareto_core::say!(
            "mac-no-start",
            path = bundle.display().to_string(),
            status = status.to_string()
        )),
    }
}

#[cfg(test)]
mod tests {
    use std::mem::{align_of, offset_of, size_of};

    use super::*;

    /// The numbers come from a C program with the header of the system. They
    /// are the same on both processors.
    #[test]
    fn the_parameters_lie_where_the_system_reads_them() {
        assert_eq!(size_of::<Parameters>(), 52);
        assert_eq!(align_of::<Parameters>(), 2);
        assert_eq!(offset_of!(Parameters, flags), 8);
        assert_eq!(offset_of!(Parameters, application), 12);
        assert_eq!(offset_of!(Parameters, context), 20);
        assert_eq!(offset_of!(Parameters, environment), 28);
        assert_eq!(offset_of!(Parameters, arguments), 36);
        assert_eq!(offset_of!(Parameters, first_event), 44);
    }

    #[test]
    fn a_missing_app_is_an_error() {
        let problem = another_instance(Path::new("/no/such.app"), &[], true);
        assert_eq!(problem, Err("/no/such.app cannot be found".to_owned()));
    }
}
