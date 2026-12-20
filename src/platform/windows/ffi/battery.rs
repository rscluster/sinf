//! Battery class device queries through SetupAPI and `IOCTL_BATTERY_*`.

use std::ffi::c_void;
use std::mem::{MaybeUninit, offset_of, size_of};

use windows::Win32::Devices::DeviceAndDriverInstallation::{
    DIGCF_DEVICEINTERFACE, DIGCF_PRESENT, GUID_DEVCLASS_BATTERY, HDEVINFO,
    SP_DEVICE_INTERFACE_DATA, SP_DEVICE_INTERFACE_DETAIL_DATA_W, SetupDiDestroyDeviceInfoList,
    SetupDiEnumDeviceInterfaces, SetupDiGetClassDevsW, SetupDiGetDeviceInterfaceDetailW,
};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, FILE_ATTRIBUTE_NORMAL, FILE_GENERIC_READ, FILE_GENERIC_WRITE, FILE_SHARE_READ,
    FILE_SHARE_WRITE, OPEN_EXISTING,
};
use windows::Win32::System::IO::DeviceIoControl;
use windows::Win32::System::Power::{
    BATTERY_CAPACITY_RELATIVE, BATTERY_INFORMATION, BATTERY_QUERY_INFORMATION,
    BATTERY_QUERY_INFORMATION_LEVEL, BATTERY_STATUS, BATTERY_SYSTEM_BATTERY, BATTERY_UNKNOWN_RATE,
    BATTERY_UNKNOWN_TIME, BATTERY_UNKNOWN_VOLTAGE, BATTERY_WAIT_STATUS, BatteryDeviceName,
    BatteryEstimatedTime, BatteryInformation, BatteryManufactureName, BatterySerialNumber,
    BatteryTemperature, CallNtPowerInformation, GUID_DEVICE_BATTERY,
    IOCTL_BATTERY_QUERY_INFORMATION, IOCTL_BATTERY_QUERY_STATUS, IOCTL_BATTERY_QUERY_TAG,
    SYSTEM_BATTERY_STATE, SystemBatteryState,
};
use windows::core::PCWSTR;

use super::HandleWrapper;

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct BatteryDevice {
    pub(crate) name: Option<String>,
    pub(crate) manufacturer: Option<String>,
    pub(crate) serial: Option<String>,
    pub(crate) technology: Option<String>,
    pub(crate) designed_capacity_mwh: Option<u32>,
    pub(crate) full_charged_capacity_mwh: Option<u32>,
    pub(crate) cycle_count: Option<u32>,
    pub(crate) temperature_tenths_kelvin: Option<u32>,
    pub(crate) capacity_mwh: Option<u32>,
    pub(crate) voltage_mv: Option<u32>,
    pub(crate) rate_mw: Option<i32>,
    pub(crate) estimated_time_seconds: Option<u64>,
    pub(crate) power_state: Option<u32>,
    pub(crate) capacity_relative: bool,
    pub(crate) system_battery: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct SystemBatteryState {
    pub(crate) ac_online: Option<bool>,
    pub(crate) battery_present: Option<bool>,
    pub(crate) charging: Option<bool>,
    pub(crate) discharging: Option<bool>,
    pub(crate) max_capacity_mwh: Option<u32>,
    pub(crate) remaining_capacity_mwh: Option<u32>,
    pub(crate) rate_mw: Option<u32>,
    pub(crate) estimated_time_seconds: Option<u64>,
}

struct DevInfoSet(HDEVINFO);

impl Drop for DevInfoSet {
    fn drop(&mut self) {
        let _ = unsafe { SetupDiDestroyDeviceInfoList(self.0) };
    }
}

fn battery_interface_paths() -> Vec<Vec<u16>> {
    let Ok(dev_info_set) = (unsafe {
        SetupDiGetClassDevsW(
            Some(&GUID_DEVCLASS_BATTERY),
            PCWSTR::null(),
            None,
            DIGCF_PRESENT | DIGCF_DEVICEINTERFACE,
        )
    }) else {
        return Vec::new();
    };
    let dev_info_set = DevInfoSet(dev_info_set);

    let mut paths = Vec::new();
    let mut index = 0u32;
    loop {
        let mut interface_data = SP_DEVICE_INTERFACE_DATA {
            cbSize: size_of::<SP_DEVICE_INTERFACE_DATA>() as u32,
            ..Default::default()
        };
        if unsafe {
            SetupDiEnumDeviceInterfaces(
                dev_info_set.0,
                None,
                &GUID_DEVICE_BATTERY,
                index,
                &mut interface_data,
            )
        }
        .is_err()
        {
            break;
        }
        index += 1;

        let mut required = 0u32;
        let _ = unsafe {
            SetupDiGetDeviceInterfaceDetailW(
                dev_info_set.0,
                &interface_data,
                None,
                0,
                Some(&mut required),
                None,
            )
        };
        if required == 0 {
            continue;
        }

        // Keep the detail buffer aligned for the structure header.
        let mut buffer = vec![0u64; (required as usize).div_ceil(8)];
        let detail_ptr = buffer.as_mut_ptr() as *mut SP_DEVICE_INTERFACE_DETAIL_DATA_W;
        unsafe {
            (*detail_ptr).cbSize = size_of::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>() as u32;
        }
        if unsafe {
            SetupDiGetDeviceInterfaceDetailW(
                dev_info_set.0,
                &interface_data,
                Some(detail_ptr),
                required,
                Some(&mut required),
                None,
            )
        }
        .is_err()
        {
            continue;
        }

        let offset = offset_of!(SP_DEVICE_INTERFACE_DETAIL_DATA_W, DevicePath);
        let max_words = (required as usize).saturating_sub(offset) / 2;
        if max_words == 0 {
            continue;
        }
        let path_ptr = unsafe { (detail_ptr as *const u8).add(offset) as *const u16 };
        let mut path = Vec::new();
        for position in 0..max_words {
            let word = unsafe { *path_ptr.add(position) };
            if word == 0 {
                break;
            }
            path.push(word);
        }
        if !path.is_empty() {
            path.push(0);
            paths.push(path);
        }
    }
    paths
}

fn open_battery(path: &[u16]) -> Option<HandleWrapper> {
    let handle = unsafe {
        CreateFileW(
            PCWSTR::from_raw(path.as_ptr()),
            FILE_GENERIC_READ.0 | FILE_GENERIC_WRITE.0,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            None,
            OPEN_EXISTING,
            FILE_ATTRIBUTE_NORMAL,
            None,
        )
    }
    .ok()?;
    HandleWrapper::new(handle)
}

fn ioctl_bytes(
    handle: &HandleWrapper,
    code: u32,
    input: Option<&[u8]>,
    output: &mut [u8],
) -> Option<u32> {
    let mut returned = 0u32;
    unsafe {
        DeviceIoControl(
            handle.raw(),
            code,
            input.map(|bytes| bytes.as_ptr().cast::<c_void>()),
            input.map(|bytes| bytes.len() as u32).unwrap_or(0),
            Some(output.as_mut_ptr().cast()),
            output.len() as u32,
            Some(&mut returned),
            None,
        )
    }
    .ok()?;
    Some(returned)
}

fn query_tag(handle: &HandleWrapper) -> Option<u32> {
    let mut output = [0u8; 4];
    let returned = ioctl_bytes(
        handle,
        IOCTL_BATTERY_QUERY_TAG,
        Some(&0u32.to_ne_bytes()),
        &mut output,
    )?;
    if returned < 4 {
        return None;
    }
    let tag = u32::from_ne_bytes(output);
    (tag != 0).then_some(tag)
}

fn query_information_input(
    level: BATTERY_QUERY_INFORMATION_LEVEL,
) -> [u8; size_of::<BATTERY_QUERY_INFORMATION>()] {
    let mut input = [0u8; size_of::<BATTERY_QUERY_INFORMATION>()];
    input[..4].copy_from_slice(&0u32.to_ne_bytes());
    input[4..8].copy_from_slice(&level.0.to_ne_bytes());
    input
}

fn query_struct<T: Copy>(handle: &HandleWrapper, code: u32, input: &[u8]) -> Option<T> {
    let mut value = MaybeUninit::<T>::zeroed();
    let output =
        unsafe { std::slice::from_raw_parts_mut(value.as_mut_ptr() as *mut u8, size_of::<T>()) };
    let returned = ioctl_bytes(handle, code, Some(input), output)?;
    if (returned as usize) < size_of::<T>() {
        return None;
    }
    Some(unsafe { value.assume_init() })
}

fn query_u32(
    handle: &HandleWrapper,
    tag: u32,
    level: BATTERY_QUERY_INFORMATION_LEVEL,
) -> Option<u32> {
    let mut input = query_information_input(level);
    input[..4].copy_from_slice(&tag.to_ne_bytes());
    let mut output = [0u8; 4];
    let returned = ioctl_bytes(
        handle,
        IOCTL_BATTERY_QUERY_INFORMATION,
        Some(&input),
        &mut output,
    )?;
    (returned >= 4).then(|| u32::from_ne_bytes(output))
}

fn query_string(
    handle: &HandleWrapper,
    tag: u32,
    level: BATTERY_QUERY_INFORMATION_LEVEL,
) -> Option<String> {
    let mut input = query_information_input(level);
    input[..4].copy_from_slice(&tag.to_ne_bytes());
    let mut output = [0u8; 512];
    let returned = ioctl_bytes(
        handle,
        IOCTL_BATTERY_QUERY_INFORMATION,
        Some(&input),
        &mut output,
    )?;
    if returned < 2 {
        return None;
    }
    let len = (returned as usize).min(output.len()) / 2;
    let words = (0..len)
        .map(|index| u16::from_ne_bytes([output[index * 2], output[index * 2 + 1]]))
        .collect::<Vec<_>>();
    let value = String::from_utf16_lossy(&words)
        .trim_end_matches('\0')
        .trim()
        .to_owned();
    (!value.is_empty()).then_some(value)
}

fn query_device(path: &[u16]) -> Option<BatteryDevice> {
    let handle = open_battery(path)?;
    let tag = query_tag(&handle)?;
    let mut device = BatteryDevice::default();

    let info_input = query_information_input(BatteryInformation);
    if let Some(info) =
        query_struct::<BATTERY_INFORMATION>(&handle, IOCTL_BATTERY_QUERY_INFORMATION, &info_input)
    {
        device.capacity_relative = info.Capabilities & BATTERY_CAPACITY_RELATIVE != 0;
        device.system_battery = info.Capabilities & BATTERY_SYSTEM_BATTERY != 0;
        if !device.capacity_relative {
            device.designed_capacity_mwh = (info.DesignedCapacity != 0
                && info.DesignedCapacity != u32::MAX)
                .then_some(info.DesignedCapacity);
            device.full_charged_capacity_mwh = (info.FullChargedCapacity != 0
                && info.FullChargedCapacity != u32::MAX)
                .then_some(info.FullChargedCapacity);
        }
        device.cycle_count =
            (info.CycleCount != 0 && info.CycleCount != u32::MAX).then_some(info.CycleCount);
        let chemistry = &info.Chemistry;
        if chemistry.iter().any(|byte| *byte != 0) {
            let code = String::from_utf8_lossy(chemistry)
                .trim_end_matches('\0')
                .trim()
                .to_owned();
            if !code.is_empty() {
                device.technology = Some(code);
            }
        }
    }

    device.name = query_string(&handle, tag, BatteryDeviceName);
    device.manufacturer = query_string(&handle, tag, BatteryManufactureName);
    device.serial = query_string(&handle, tag, BatterySerialNumber);
    device.temperature_tenths_kelvin = query_u32(&handle, tag, BatteryTemperature);
    let estimated = query_u32(&handle, tag, BatteryEstimatedTime);
    device.estimated_time_seconds = estimated
        .filter(|value| *value != BATTERY_UNKNOWN_TIME && *value != 0)
        .map(u64::from);

    let wait_status = BATTERY_WAIT_STATUS {
        BatteryTag: tag,
        Timeout: 0,
        PowerState: 0,
        LowCapacity: 0,
        HighCapacity: 0,
    };
    let status_input = unsafe {
        std::slice::from_raw_parts(
            &wait_status as *const BATTERY_WAIT_STATUS as *const u8,
            size_of::<BATTERY_WAIT_STATUS>(),
        )
    };
    if let Some(status) =
        query_struct::<BATTERY_STATUS>(&handle, IOCTL_BATTERY_QUERY_STATUS, status_input)
    {
        device.power_state = Some(status.PowerState);
        if !device.capacity_relative && status.Capacity != u32::MAX {
            device.capacity_mwh = Some(status.Capacity);
        }
        if status.Voltage != BATTERY_UNKNOWN_VOLTAGE && status.Voltage != 0 {
            device.voltage_mv = Some(status.Voltage);
        }
        if status.Rate != BATTERY_UNKNOWN_RATE as i32 {
            device.rate_mw = Some(status.Rate);
        }
    }

    Some(device)
}

pub(crate) fn battery_devices() -> Vec<BatteryDevice> {
    battery_interface_paths()
        .iter()
        .filter_map(|path| query_device(path))
        .collect()
}

pub(crate) fn system_battery_state() -> Option<SystemBatteryState> {
    let mut state = SYSTEM_BATTERY_STATE::default();
    let status = unsafe {
        CallNtPowerInformation(
            SystemBatteryState,
            None,
            0,
            Some(&mut state as *mut SYSTEM_BATTERY_STATE as *mut c_void),
            size_of::<SYSTEM_BATTERY_STATE>() as u32,
        )
    };
    if !status.is_ok() {
        return None;
    }

    let boolean = |value: u8| match value {
        0 => Some(false),
        1 => Some(true),
        _ => None,
    };
    let present = boolean(state.BatteryPresent);
    let max_capacity =
        (present != Some(false) && state.MaxCapacity != 0 && state.MaxCapacity != u32::MAX)
            .then_some(state.MaxCapacity);
    let remaining_capacity = (present != Some(false) && max_capacity.is_some())
        .then_some(state.RemainingCapacity)
        .filter(|value| *value != u32::MAX);

    Some(SystemBatteryState {
        ac_online: boolean(state.AcOnLine),
        battery_present: present,
        charging: boolean(state.Charging),
        discharging: boolean(state.Discharging),
        max_capacity_mwh: max_capacity,
        remaining_capacity_mwh: remaining_capacity,
        rate_mw: (present != Some(false) && state.Rate != 0 && state.Rate != u32::MAX)
            .then_some(state.Rate),
        estimated_time_seconds: (present != Some(false)
            && state.EstimatedTime != 0
            && state.EstimatedTime != u32::MAX)
            .then_some(u64::from(state.EstimatedTime)),
    })
}
