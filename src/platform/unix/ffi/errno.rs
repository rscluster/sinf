#![allow(unused_imports)]

cfg_select! {
    any(target_os = "macos", target_os = "ios") => {
        pub(crate) use libc::__error as libc_errno;
    }
    any(target_os = "linux", target_os = "android") => {
        #[cfg(target_os = "linux")]
        pub(crate) use libc::__errno_location as libc_errno;
        #[cfg(target_os = "android")]
        pub(crate) use libc::__errno as libc_errno;
    }
    target_os = "freebsd" => {
        pub(crate) use libc::__error as libc_errno;
    }
    target_os = "netbsd" => {
        pub(crate) use libc::__errno as libc_errno;
    }
    _ => {
        compile_error!("Invalid cfg!");
    }
}

/// Clears the thread-local errno value.
#[allow(dead_code)]
pub(crate) fn clear_errno() {
    // SAFETY: `libc_errno` returns a valid thread-local pointer on supported Unix targets.
    unsafe {
        let errno = libc_errno();
        if !errno.is_null() {
            *errno = 0;
        }
    }
}
