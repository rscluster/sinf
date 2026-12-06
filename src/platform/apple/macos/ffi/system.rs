use std::ffi::CStr;

use objc2_core_foundation::{CFData, CFString};
use objc2_io_kit::{kIOPlatformSerialNumberKey, kIOPlatformUUIDKey};

pub(crate) fn io_platform_property(key: &str) -> Option<String> {
    let service = crate::sys::ffi::io_kit::matching_service(c"IOPlatformExpertDevice")?;

    let key = CFString::from_str(key);
    let properties = service.property(&key)?;

    if let Some(value) = properties.downcast_ref::<CFString>() {
        return Some(value.to_string());
    }

    let data = properties.downcast_ref::<CFData>()?;
    let bytes = data.to_vec();
    CStr::from_bytes_with_nul(&bytes)
        .ok()
        .and_then(|value| value.to_str().ok())
        .map(str::to_owned)
}

fn platform_property(key: &CStr) -> Option<String> {
    let key = std::str::from_utf8(key.to_bytes()).ok()?;
    io_platform_property(key)
}

pub(crate) fn platform_serial_number() -> Option<String> {
    platform_property(kIOPlatformSerialNumberKey)
}

pub(crate) fn platform_uuid() -> Option<String> {
    platform_property(kIOPlatformUUIDKey)
}
