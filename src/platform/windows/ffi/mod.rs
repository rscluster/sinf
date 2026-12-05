#[cfg(feature = "component")]
pub(crate) mod component;
#[cfg(feature = "system")]
pub(crate) mod cpu;
#[cfg(feature = "disk")]
pub(crate) mod disk;
#[cfg(feature = "gpu")]
pub(crate) mod gpu;
#[cfg(any(feature = "disk", feature = "system"))]
mod handle;
#[cfg(feature = "network")]
pub(crate) mod network;
#[cfg(feature = "system")]
pub(crate) mod process;
#[cfg(any(feature = "user", feature = "system"))]
pub(crate) mod sid;
#[cfg(feature = "system")]
mod smbios;
#[cfg(feature = "system")]
pub(crate) mod system;
#[cfg(feature = "user")]
pub(crate) mod user;

#[cfg(any(feature = "disk", feature = "system"))]
pub(crate) use self::handle::HandleWrapper;
#[cfg(feature = "system")]
pub(crate) use self::smbios::*;

#[cfg(any(feature = "user", feature = "system"))]
pub(crate) unsafe fn to_utf8_str(p: windows::core::PWSTR) -> String {
    if p.is_null() {
        return String::new();
    }

    unsafe {
        p.to_string().unwrap_or_else(|_error| {
            sinf_debug!("Failed to convert to UTF-16 string: {}", _error);
            String::new()
        })
    }
}
