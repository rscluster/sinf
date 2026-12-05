#[cfg(any(feature = "disk", feature = "system"))]
pub(crate) fn c_buf_to_utf8_str(buf: &[libc::c_char]) -> Option<&str> {
    unsafe {
        let buf: &[u8] = std::slice::from_raw_parts(buf.as_ptr() as _, buf.len());
        std::str::from_utf8(if let Some(pos) = buf.iter().position(|x| *x == 0) {
            &buf[..pos]
        } else {
            buf
        })
        .ok()
    }
}

#[cfg(any(feature = "disk", feature = "system"))]
pub(crate) fn c_buf_to_utf8_string(buf: &[libc::c_char]) -> Option<String> {
    c_buf_to_utf8_str(buf).map(|s| s.to_owned())
}

#[cfg(any(feature = "network", feature = "system"))]
pub(crate) fn c_buf_to_os_str(buf: &[libc::c_char]) -> &std::ffi::OsStr {
    use std::os::unix::ffi::OsStrExt;

    unsafe {
        let buf: &[u8] = std::slice::from_raw_parts(buf.as_ptr() as _, buf.len());
        std::ffi::OsStr::from_bytes(if let Some(pos) = buf.iter().position(|x| *x == 0) {
            &buf[..pos]
        } else {
            buf
        })
    }
}

#[cfg(any(feature = "network", feature = "system"))]
pub(crate) fn c_buf_to_os_string(buf: &[libc::c_char]) -> std::ffi::OsString {
    c_buf_to_os_str(buf).to_owned()
}

#[cfg(feature = "system")]
pub(crate) fn from_cstr_array(ptr: *const *const libc::c_char) -> Vec<std::ffi::OsString> {
    use std::ffi::{CStr, OsStr, OsString};
    use std::os::unix::ffi::OsStrExt;

    if ptr.is_null() {
        return Vec::new();
    }
    let mut max = 0;
    loop {
        unsafe {
            let ptr = ptr.add(max);
            if (*ptr).is_null() {
                break;
            }
        }
        max += 1;
    }
    if max == 0 {
        return Vec::new();
    }
    let mut ret = Vec::with_capacity(max);

    for pos in 0..max {
        unsafe {
            let p = ptr.add(pos);
            ret.push(OsStr::from_bytes(CStr::from_ptr(*p).to_bytes()).to_os_string());
        }
    }
    ret
}

#[cfg(feature = "system")]
pub(crate) fn get_kenv_var(name: &[u8]) -> Option<String> {
    let mut buf: [libc::c_char; libc::KENV_MVALLEN as usize] = [0; libc::KENV_MVALLEN as usize];

    let size = unsafe {
        libc::kenv(
            libc::KENV_GET as _,
            name.as_ptr() as _,
            buf.as_mut_ptr() as _,
            buf.len() as _,
        ) as isize
    };

    // Returns a strictly negative number on error.
    if size < 0 {
        return None;
    }

    c_buf_to_utf8_string(&buf[..size as usize])
}
