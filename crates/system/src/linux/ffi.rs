//! The C library's regional formats. This is the only module of the Linux
//! system port that calls unsafe code. A locale belongs to this call only.
//! Nothing changes the process locale and no C pointer leaves the module.
#![allow(unsafe_code)]

/// Use the grouping of LC_NUMERIC, even while the desktop starts up. GTK
/// may not have installed the user's locale yet.
pub fn integer(value: u64) -> Option<String> {
    let mut buffer = [0_u8; 128];
    // SAFETY: the empty string asks for the environment's numeric locale.
    // The returned locale is private. Between installing it on this thread
    // and restoring the previous locale there is only one C call. Its format
    // takes an unsigned long long and the buffer has exactly the given size.
    let length = unsafe {
        let locale = libc::newlocale(libc::LC_NUMERIC_MASK, c"".as_ptr(), std::ptr::null_mut());
        if locale.is_null() {
            return None;
        }
        let previous = libc::uselocale(locale);
        if previous.is_null() {
            libc::freelocale(locale);
            return None;
        }
        let length = libc::snprintf(
            buffer.as_mut_ptr().cast(),
            buffer.len(),
            c"%'llu".as_ptr(),
            value as libc::c_ulonglong,
        );
        if libc::uselocale(previous).is_null() {
            // A locale that might still be in use must not be freed.
            return None;
        }
        libc::freelocale(locale);
        length
    };
    let length = usize::try_from(length).ok()?;
    if length == 0 || length >= buffer.len() {
        return None;
    }
    std::str::from_utf8(&buffer[..length])
        .ok()
        .map(str::to_owned)
}
