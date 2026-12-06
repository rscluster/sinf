use std::path::PathBuf;

use crate::hardware::StorageDevice;
use crate::sys::ffi::disk::{DiskDeviceKind, get_disk_kind};
use crate::sys::ffi::disk_details::{
    drive_layout, open_physical_drive, physical_drive_size, storage_device_info,
};

pub(super) fn load() -> Vec<StorageDevice> {
    let mut devices = Vec::new();
    for number in 0..32 {
        let Some(handle) = open_physical_drive(number) else {
            continue;
        };
        let size_bytes = physical_drive_size(&handle).or_else(|| {
            let total = drive_layout(&handle)
                .iter()
                .map(|partition| partition.length)
                .sum::<u64>();
            (total > 0).then_some(total)
        });
        let Some(size_bytes) = size_bytes else {
            continue;
        };
        let info = storage_device_info(&handle).unwrap_or_default();
        let kind = get_disk_kind(&handle);
        devices.push(StorageDevice {
            name: format!("PhysicalDrive{number}"),
            path: PathBuf::from(format!(r"\\.\PhysicalDrive{number}")),
            model: info.model,
            serial: info.serial,
            firmware: info.firmware,
            vendor: info.vendor,
            size_bytes,
            removable: kind == DiskDeviceKind::External,
            rotational: kind == DiskDeviceKind::Hdd,
        });
    }
    devices
}
