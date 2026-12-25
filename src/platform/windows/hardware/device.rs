use std::mem::size_of;

use windows::Win32::Devices::DeviceAndDriverInstallation::{
    DIGCF_ALLCLASSES, DIGCF_PRESENT, HDEVINFO, SETUP_DI_REGISTRY_PROPERTY, SP_DEVINFO_DATA,
    SPDRP_ADDRESS, SPDRP_BUSNUMBER, SPDRP_CLASS, SPDRP_DEVICEDESC, SPDRP_DRIVER, SPDRP_HARDWAREID,
    SPDRP_MFG, SPDRP_SERVICE, SetupDiDestroyDeviceInfoList, SetupDiEnumDeviceInfo,
    SetupDiGetClassDevsW, SetupDiGetDevicePropertyW, SetupDiGetDeviceRegistryPropertyW,
};
use windows::Win32::Devices::Properties::{
    DEVPKEY_Device_Numa_Node, DEVPROP_TYPE_UINT32, DEVPROPTYPE,
};
use windows::Win32::Foundation::{DEVPROPKEY, ERROR_INSUFFICIENT_BUFFER};
use windows::core::{GUID, PCWSTR};

const PCI_PROPERTY_KEY: GUID = GUID::from_u128(0x3ab22e31_8264_4b4e_9af5_a8d2d8e33e62);

const DEVPKEY_PCI_CURRENT_LINK_SPEED: DEVPROPKEY = DEVPROPKEY {
    fmtid: PCI_PROPERTY_KEY,
    pid: 9,
};
const DEVPKEY_PCI_CURRENT_LINK_WIDTH: DEVPROPKEY = DEVPROPKEY {
    fmtid: PCI_PROPERTY_KEY,
    pid: 10,
};
const DEVPKEY_PCI_MAX_LINK_SPEED: DEVPROPKEY = DEVPROPKEY {
    fmtid: PCI_PROPERTY_KEY,
    pid: 11,
};
const DEVPKEY_PCI_MAX_LINK_WIDTH: DEVPROPKEY = DEVPROPKEY {
    fmtid: PCI_PROPERTY_KEY,
    pid: 12,
};

pub(crate) struct DeviceEntry {
    pub(crate) description: Option<String>,
    pub(crate) manufacturer: Option<String>,
    pub(crate) hardware_ids: Vec<String>,
    pub(crate) driver: Option<String>,
    pub(crate) class: Option<String>,
    pub(crate) bus_number: Option<u32>,
    pub(crate) address: Option<u32>,
    pub(crate) current_link_speed_gtps: Option<f32>,
    pub(crate) current_link_width: Option<u8>,
    pub(crate) max_link_speed_gtps: Option<f32>,
    pub(crate) max_link_width: Option<u8>,
    pub(crate) numa_node: Option<i32>,
}

struct ClassDevs(HDEVINFO);

impl ClassDevs {
    fn new(enumerator: Option<&str>) -> Option<Self> {
        let wide: Vec<u16> = enumerator
            .map(|name| name.encode_utf16().chain(std::iter::once(0)).collect())
            .unwrap_or_default();
        let enumerator_ptr = if wide.is_empty() {
            PCWSTR::null()
        } else {
            PCWSTR::from_raw(wide.as_ptr())
        };
        unsafe {
            SetupDiGetClassDevsW(None, enumerator_ptr, None, DIGCF_PRESENT | DIGCF_ALLCLASSES)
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

/// Only PCI and USB entries are consumed from this list (`pci::load` and
/// `usb::load`). Enumerating those two bus enumerators yields the same
/// devices as scanning every present device class and filtering by hardware
/// id, without paying SetupAPI property reads for all other devices.
pub(crate) fn present_devices() -> Vec<DeviceEntry> {
    let mut devices = Vec::new();
    for enumerator in ["PCI", "USB"] {
        collect_enumerator(enumerator, &mut devices);
    }
    devices
}

fn collect_enumerator(enumerator: &str, devices: &mut Vec<DeviceEntry>) {
    let Some(dev_info_set) = ClassDevs::new(Some(enumerator)) else {
        return;
    };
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
        let is_pci = hardware_ids.iter().any(|id| id.starts_with("PCI\\"));
        let is_usb = hardware_ids.iter().any(|id| id.starts_with("USB\\"));
        if is_pci || is_usb {
            devices.push(read_device(dev_info_set.0, &dev_info_data, hardware_ids));
        }
    }
}

/// Reads the properties each consumer needs: PCI link/NUMA/class data for
/// PCI devices, descriptive strings for USB devices. Reading only those
/// properties (instead of all of them for every present device) keeps the
/// SetupAPI walk cheap.
fn read_device(
    h_dev_info: HDEVINFO,
    dev_info_data: &SP_DEVINFO_DATA,
    hardware_ids: Vec<String>,
) -> DeviceEntry {
    let driver = get_string_property(h_dev_info, dev_info_data, SPDRP_SERVICE)
        .or_else(|| get_string_property(h_dev_info, dev_info_data, SPDRP_DRIVER));
    let bus_number = get_u32_property(h_dev_info, dev_info_data, SPDRP_BUSNUMBER);
    let address = get_u32_property(h_dev_info, dev_info_data, SPDRP_ADDRESS);
    if hardware_ids.iter().any(|id| id.starts_with("PCI\\")) {
        DeviceEntry {
            description: None,
            manufacturer: None,
            hardware_ids,
            driver,
            class: get_string_property(h_dev_info, dev_info_data, SPDRP_CLASS),
            bus_number,
            address,
            current_link_speed_gtps: get_u32_device_property(
                h_dev_info,
                dev_info_data,
                &DEVPKEY_PCI_CURRENT_LINK_SPEED,
            )
            .and_then(link_speed_gtps),
            current_link_width: get_u32_device_property(
                h_dev_info,
                dev_info_data,
                &DEVPKEY_PCI_CURRENT_LINK_WIDTH,
            )
            .and_then(link_width),
            max_link_speed_gtps: get_u32_device_property(
                h_dev_info,
                dev_info_data,
                &DEVPKEY_PCI_MAX_LINK_SPEED,
            )
            .and_then(link_speed_gtps),
            max_link_width: get_u32_device_property(
                h_dev_info,
                dev_info_data,
                &DEVPKEY_PCI_MAX_LINK_WIDTH,
            )
            .and_then(link_width),
            numa_node: get_u32_device_property(
                h_dev_info,
                dev_info_data,
                &DEVPKEY_Device_Numa_Node,
            )
            .and_then(numa_node),
        }
    } else {
        DeviceEntry {
            description: get_string_property(h_dev_info, dev_info_data, SPDRP_DEVICEDESC),
            manufacturer: get_string_property(h_dev_info, dev_info_data, SPDRP_MFG),
            hardware_ids,
            driver,
            class: None,
            bus_number,
            address,
            current_link_speed_gtps: None,
            current_link_width: None,
            max_link_speed_gtps: None,
            max_link_width: None,
            numa_node: None,
        }
    }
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

fn get_u32_device_property(
    h_dev_info: HDEVINFO,
    dev_info_data: &SP_DEVINFO_DATA,
    key: &DEVPROPKEY,
) -> Option<u32> {
    let mut property_type = DEVPROPTYPE(0);
    let mut value = [0u8; 8];
    let mut required = 0u32;
    unsafe {
        SetupDiGetDevicePropertyW(
            h_dev_info,
            dev_info_data,
            key,
            &mut property_type,
            Some(value.as_mut_slice()),
            Some(&mut required),
            0,
        )
    }
    .ok()?;
    if property_type != DEVPROP_TYPE_UINT32 {
        return None;
    }
    let bytes: [u8; 4] = value[..4].try_into().ok()?;
    Some(u32::from_ne_bytes(bytes))
}

fn link_speed_gtps(value: u32) -> Option<f32> {
    match value {
        0 | u32::MAX => None,
        1 => Some(2.5),
        2 => Some(5.0),
        3 => Some(8.0),
        4 => Some(16.0),
        5 => Some(32.0),
        6 => Some(64.0),
        other => Some(other as f32),
    }
}

fn link_width(value: u32) -> Option<u8> {
    (1..=u8::MAX as u32).contains(&value).then_some(value as u8)
}

fn numa_node(value: u32) -> Option<i32> {
    (value != u32::MAX && value <= i32::MAX as u32).then_some(value as i32)
}

#[cfg(test)]
mod tests {
    use super::{link_speed_gtps, link_width, numa_node};

    #[test]
    fn converts_pcie_properties() {
        assert_eq!(link_speed_gtps(0), None);
        assert_eq!(link_speed_gtps(1), Some(2.5));
        assert_eq!(link_speed_gtps(3), Some(8.0));
        assert_eq!(link_speed_gtps(4), Some(16.0));
        assert_eq!(link_speed_gtps(8), Some(8.0));
        assert_eq!(link_width(0), None);
        assert_eq!(link_width(16), Some(16));
        assert_eq!(link_width(256), None);
        assert_eq!(numa_node(1), Some(1));
        assert_eq!(numa_node(u32::MAX), None);
    }
}
