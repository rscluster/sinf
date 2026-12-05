#[cfg(all(
    any(feature = "disk", feature = "system", feature = "user"),
    any(target_os = "macos", target_os = "ios"),
))]
pub(crate) use crate::platform::unix::ffi::utils::cstr_to_rust_with_size;

#[cfg(all(
    feature = "system",
    not(any(
        target_os = "ios",
        all(target_os = "macos", feature = "apple-sandbox",)
    ))
))]
pub(crate) use crate::platform::unix::ffi::utils::wait_process;

#[cfg(all(feature = "system", target_os = "netbsd"))]
#[allow(clippy::useless_conversion)]
pub(crate) fn realpath<P: AsRef<std::path::Path>>(path: P) -> Option<std::path::PathBuf> {
    let path = path.as_ref();
    match std::fs::read_link(path) {
        Ok(path) => Some(path),
        Err(_e) => {
            sinf_debug!("failed to get real path for {:?}: {:?}", path, _e);
            None
        }
    }
}
