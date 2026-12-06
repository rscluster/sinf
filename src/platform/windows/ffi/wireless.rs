//! Windows WLAN API bindings used by the network backend.

use std::ffi::c_void;
use std::mem::size_of;
use std::ptr::null_mut;

use windows::Win32::Foundation::HANDLE;
use windows::Win32::NetworkManagement::WiFi::{
    WLAN_CONNECTION_ATTRIBUTES, WLAN_INTERFACE_INFO_LIST, WlanCloseHandle, WlanEnumInterfaces,
    WlanFreeMemory, WlanOpenHandle, WlanQueryInterface, wlan_interface_state_connected,
    wlan_intf_opcode_channel_number, wlan_intf_opcode_current_connection,
};
use windows::core::GUID;

use crate::WirelessInfo;

pub(crate) struct WirelessRow {
    pub(crate) guid: GUID,
    pub(crate) info: WirelessInfo,
}

#[cfg(feature = "hardware")]
pub(crate) fn wireless_interface_guids() -> std::collections::HashSet<GUID> {
    let mut guids = std::collections::HashSet::new();
    let mut handle = HANDLE::default();
    let mut negotiated = 0u32;
    if unsafe { WlanOpenHandle(2, None, &mut negotiated, &mut handle) } != 0 || handle.is_invalid()
    {
        return guids;
    }

    let mut list: *mut WLAN_INTERFACE_INFO_LIST = null_mut();
    if unsafe { WlanEnumInterfaces(handle, None, &mut list) } != 0 || list.is_null() {
        let _ = unsafe { WlanCloseHandle(handle, None) };
        return guids;
    }

    unsafe {
        let interfaces = (*list).InterfaceInfo.as_ptr();
        for index in 0..(*list).dwNumberOfItems {
            guids.insert((*interfaces.add(index as usize)).InterfaceGuid);
        }
        WlanFreeMemory(list.cast());
        let _ = WlanCloseHandle(handle, None);
    }
    guids
}

pub(crate) fn wireless_interfaces() -> Vec<WirelessRow> {
    let mut rows = Vec::new();
    let mut handle = HANDLE::default();
    let mut negotiated = 0u32;

    if unsafe { WlanOpenHandle(2, None, &mut negotiated, &mut handle) } != 0 || handle.is_invalid()
    {
        return rows;
    }

    let mut list: *mut WLAN_INTERFACE_INFO_LIST = null_mut();
    if unsafe { WlanEnumInterfaces(handle, None, &mut list) } != 0 || list.is_null() {
        let _ = unsafe { WlanCloseHandle(handle, None) };
        return rows;
    }

    unsafe {
        let interfaces = (*list).InterfaceInfo.as_ptr();
        for index in 0..(*list).dwNumberOfItems {
            let interface = &*interfaces.add(index as usize);
            let Some(connection) = query::<WLAN_CONNECTION_ATTRIBUTES>(
                handle,
                &interface.InterfaceGuid,
                wlan_intf_opcode_current_connection,
            ) else {
                continue;
            };
            if connection.isState != wlan_interface_state_connected {
                continue;
            }

            let association = &connection.wlanAssociationAttributes;
            let ssid = &association.dot11Ssid;
            let ssid_len = ssid.uSSIDLength.min(ssid.ucSSID.len() as u32) as usize;
            let ssid = std::string::String::from_utf8_lossy(&ssid.ucSSID[..ssid_len]).into_owned();
            let signal_quality = association.wlanSignalQuality.min(100) as u8;
            let channel = query::<u32>(
                handle,
                &interface.InterfaceGuid,
                wlan_intf_opcode_channel_number,
            )
            .unwrap_or_default();

            rows.push(WirelessRow {
                guid: interface.InterfaceGuid,
                info: WirelessInfo {
                    ssid: (!ssid.is_empty()).then_some(ssid),
                    signal_dbm: Some(-100 + i32::from(signal_quality) / 2),
                    link_quality: Some(signal_quality),
                    frequency_mhz: frequency_from_channel(channel),
                },
            });
        }

        WlanFreeMemory(list.cast());
        let _ = WlanCloseHandle(handle, None);
    }

    rows
}

unsafe fn query<T: Copy>(
    handle: HANDLE,
    guid: &GUID,
    opcode: windows::Win32::NetworkManagement::WiFi::WLAN_INTF_OPCODE,
) -> Option<T> {
    let mut size = 0u32;
    let mut data: *mut c_void = null_mut();
    unsafe {
        if WlanQueryInterface(handle, guid, opcode, None, &mut size, &mut data, None) != 0
            || data.is_null()
            || (size as usize) < size_of::<T>()
        {
            return None;
        }
        let value = *(data as *const T);
        WlanFreeMemory(data);
        Some(value)
    }
}

fn frequency_from_channel(channel: u32) -> Option<u32> {
    match channel {
        1..=13 => Some(2407 + channel * 5),
        14 => Some(2484),
        15..=177 => Some(5000 + channel * 5),
        178..=233 => Some(5950 + channel * 5),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::frequency_from_channel;

    #[test]
    fn maps_wifi_channels_to_frequencies() {
        assert_eq!(frequency_from_channel(1), Some(2412));
        assert_eq!(frequency_from_channel(14), Some(2484));
        assert_eq!(frequency_from_channel(36), Some(5180));
        assert_eq!(frequency_from_channel(165), Some(5825));
        assert_eq!(frequency_from_channel(0), None);
    }
}
