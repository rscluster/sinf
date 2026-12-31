#[cfg(feature = "hardware")]
pub(crate) mod battery;
#[cfg(feature = "component")]
pub(crate) mod component;
#[cfg(feature = "system")]
pub(crate) mod cpu;
#[cfg(feature = "system")]
pub(crate) mod cpu_times;
#[cfg(feature = "disk")]
pub(crate) mod disk;
#[cfg(feature = "disk")]
pub(crate) mod disk_details;
#[cfg(feature = "gpu")]
pub(crate) mod gpu;
#[cfg(any(feature = "disk", feature = "system", feature = "hardware"))]
mod handle;
#[cfg(feature = "system")]
pub(crate) mod handles;
#[cfg(feature = "network")]
pub(crate) mod network;
#[cfg(feature = "network")]
pub(crate) mod network_details;
#[cfg(feature = "system")]
pub(crate) mod power;
#[cfg(feature = "system")]
pub(crate) mod process;
#[cfg(any(feature = "user", feature = "system"))]
pub(crate) mod sid;
#[cfg(any(feature = "system", feature = "hardware"))]
mod smbios;
#[cfg(feature = "system")]
pub(crate) mod system;
#[cfg(feature = "system")]
pub(crate) mod tcp_stats;
#[cfg(feature = "user")]
pub(crate) mod user;
#[cfg(feature = "network")]
pub(crate) mod wireless;

#[cfg(any(feature = "disk", feature = "system", feature = "hardware"))]
pub(crate) use self::handle::HandleWrapper;
#[cfg(any(feature = "system", feature = "hardware"))]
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
