#[cfg(any(target_os = "macos", target_os = "ios"))]
pub(crate) fn group_entries() -> Vec<(String, libc::gid_t)> {
    let mut entries = Vec::new();

    unsafe {
        libc::setgrent();
        loop {
            let gr = retry_eintr!(set_to_0 => null => libc::getgrent());
            if gr.is_null() {
                break;
            }

            if let Some(name) = crate::platform::unix::ffi::utils::cstr_to_rust((*gr).gr_name) {
                entries.push((name, (*gr).gr_gid));
            }
        }
        libc::endgrent();
    }

    entries
}
