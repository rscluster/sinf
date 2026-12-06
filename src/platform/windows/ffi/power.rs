//! Active Windows power-scheme information used by CPU details.

use std::ptr::null_mut;

use windows::Win32::Foundation::{ERROR_SUCCESS, HLOCAL, LocalFree};
use windows::Win32::System::Power::{
    PowerGetActiveScheme, PowerReadACValueIndex, PowerReadDCValueIndex, PowerReadFriendlyName,
};
use windows::Win32::System::SystemServices::{
    GUID_PROCESSOR_SETTINGS_SUBGROUP, GUID_PROCESSOR_THROTTLE_MAXIMUM,
    GUID_PROCESSOR_THROTTLE_MINIMUM,
};
use windows::core::GUID;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct PowerSchemeInfo {
    pub(crate) name: Option<String>,
    pub(crate) throttle_min_percent: Option<u32>,
    pub(crate) throttle_max_percent: Option<u32>,
}

pub(crate) fn active_scheme_info() -> Option<PowerSchemeInfo> {
    let mut active: *mut GUID = null_mut();
    let result = unsafe { PowerGetActiveScheme(None, &mut active) };
    if result != ERROR_SUCCESS || active.is_null() {
        return None;
    }
    let scheme = unsafe { *active };
    let _ = unsafe { LocalFree(Some(HLOCAL(active as _))) };

    Some(PowerSchemeInfo {
        name: friendly_name(&scheme),
        throttle_min_percent: read_throttle(&scheme, &GUID_PROCESSOR_THROTTLE_MINIMUM),
        throttle_max_percent: read_throttle(&scheme, &GUID_PROCESSOR_THROTTLE_MAXIMUM),
    })
}

fn friendly_name(scheme: &GUID) -> Option<String> {
    let mut size = 0u32;
    let result = unsafe { PowerReadFriendlyName(None, Some(scheme), None, None, None, &mut size) };
    if result != ERROR_SUCCESS || size == 0 {
        return None;
    }

    let mut buffer = vec![0u8; size as usize];
    let result = unsafe {
        PowerReadFriendlyName(
            None,
            Some(scheme),
            None,
            None,
            Some(buffer.as_mut_ptr()),
            &mut size,
        )
    };
    if result != ERROR_SUCCESS {
        return None;
    }

    let words = buffer[..size as usize]
        .chunks(2)
        .map(|pair| u16::from_ne_bytes([pair[0], pair[1]]))
        .collect::<Vec<_>>();
    let name = String::from_utf16_lossy(&words)
        .trim_end_matches('\0')
        .to_owned();
    (!name.is_empty()).then_some(name)
}

fn read_throttle(scheme: &GUID, setting: &GUID) -> Option<u32> {
    let mut value = 0u32;
    let result = unsafe {
        PowerReadACValueIndex(
            None,
            Some(scheme),
            Some(&GUID_PROCESSOR_SETTINGS_SUBGROUP),
            Some(setting),
            &mut value,
        )
    };
    if result == ERROR_SUCCESS {
        return Some(value);
    }

    let result = unsafe {
        PowerReadDCValueIndex(
            None,
            Some(scheme),
            Some(&GUID_PROCESSOR_SETTINGS_SUBGROUP),
            Some(setting),
            &mut value,
        )
    };
    (result == ERROR_SUCCESS.0).then_some(value)
}
