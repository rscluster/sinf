use std::mem::size_of;

use windows::Win32::Devices::DeviceAndDriverInstallation::{
    DIGCF_ALLCLASSES, DIGCF_PRESENT, HDEVINFO, SETUP_DI_REGISTRY_PROPERTY, SP_DEVINFO_DATA,
    SPDRP_ADDRESS, SPDRP_BUSNUMBER, SPDRP_CLASS, SPDRP_DEVICEDESC, SPDRP_DRIVER, SPDRP_HARDWAREID,
    SPDRP_MFG, SPDRP_SERVICE, SetupDiDestroyDeviceInfoList, SetupDiEnumDeviceInfo,
    SetupDiGetClassDevsW, SetupDiGetDeviceRegistryPropertyW,
};
use windows::Win32::Foundation::ERROR_INSUFFICIENT_BUFFER;
use windows::core::PCWSTR;

pub(crate) struct DeviceEntry {
    pub(crate) description: Option<String>,
    pub(crate) manufacturer: Option<String>,
    pub(crate) hardware_ids: Vec<String>,
    pub(crate) driver: Option<String>,
    pub(crate) class: Option<String>,
    pub(crate) bus_number: Option<u32>,
    pub(crate) address: Option<u32>,
}

struct ClassDevs(HDEVINFO);

impl ClassDevs {
    fn new() -> Option<Self> {
        unsafe {
            SetupDiGetClassDevsW(None, PCWSTR::null(), None, DIGCF_PRESENT | DIGCF_ALLCLASSES)
                .ok()
                .map(Self)
        }
    }
}

impl Drop for ClassDevs {
    fn drop(&mut self) {
        unsafe {
            let _ = SetupDiDestroyDeviceInfoList(self.0);
        }
    }
}

pub(crate) fn present_devices() -> Vec<DeviceEntry> {
    let Some(dev_info_set) = ClassDevs::new() else {
        return Vec::new();
    };

    let mut devices = Vec::new();
    let mut index = 0u32;
    let mut dev_info_data = SP_DEVINFO_DATA {
        cbSize: size_of::<SP_DEVINFO_DATA>() as u32,
        ..Default::default()
    };

    while unsafe { SetupDiEnumDeviceInfo(dev_info_set.0, index, &mut dev_info_data) }.is_ok() {
        index += 1;
        let hardware_ids: Vec<String> =
            get_string_property(dev_info_set.0, &dev_info_data, SPDRP_HARDWAREID)
                .map(|value| {
                    value
                        .split('\0')
                        .filter(|item| !item.is_empty())
                        .map(str::to_owned)
                        .collect()
                })
                .unwrap_or_default();
        if hardware_ids.is_empty() {
            continue;
        }

        devices.push(DeviceEntry {
            description: get_string_property(dev_info_set.0, &dev_info_data, SPDRP_DEVICEDESC),
            manufacturer: get_string_property(dev_info_set.0, &dev_info_data, SPDRP_MFG),
            hardware_ids,
            driver: get_string_property(dev_info_set.0, &dev_info_data, SPDRP_SERVICE)
                .or_else(|| get_string_property(dev_info_set.0, &dev_info_data, SPDRP_DRIVER)),
            class: get_string_property(dev_info_set.0, &dev_info_data, SPDRP_CLASS),
            bus_number: get_u32_property(dev_info_set.0, &dev_info_data, SPDRP_BUSNUMBER),
            address: get_u32_property(dev_info_set.0, &dev_info_data, SPDRP_ADDRESS),
        });
    }

    devices
}

fn get_string_property(
    h_dev_info: HDEVINFO,
    dev_info_data: &SP_DEVINFO_DATA,
    key: SETUP_DI_REGISTRY_PROPERTY,
) -> Option<String> {
    let mut buffer = vec![0u8; 2048];
    let mut required = 0u32;

    for _ in 0..3 {
        match unsafe {
            SetupDiGetDeviceRegistryPropertyW(
                h_dev_info,
                dev_info_data,
                key,
                None,
                Some(&mut buffer),
                Some(&mut required),
            )
        } {
            Ok(()) => {
                let words = buffer[..required as usize]
                    .chunks(2)
                    .map(|pair| u16::from_ne_bytes([pair[0], pair[1]]))
                    .collect::<Vec<_>>();
                return Some(
                    String::from_utf16_lossy(&words)
                        .trim_end_matches('\0')
                        .to_owned(),
                );
            }
            Err(error) if error.code() == ERROR_INSUFFICIENT_BUFFER.to_hresult() => {
                buffer.resize(required.max(2048) as usize, 0);
            }
            Err(_) => return None,
        }
    }
    None
}

fn get_u32_property(
    h_dev_info: HDEVINFO,
    dev_info_data: &SP_DEVINFO_DATA,
    key: SETUP_DI_REGISTRY_PROPERTY,
) -> Option<u32> {
    let mut value = [0u8; 4];
    let mut required = 0u32;
    unsafe {
        SetupDiGetDeviceRegistryPropertyW(
            h_dev_info,
            dev_info_data,
            key,
            None,
            Some(&mut value),
            Some(&mut required),
        )
    }
    .ok()?;
    Some(u32::from_ne_bytes(value))
}
