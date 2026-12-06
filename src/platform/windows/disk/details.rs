use std::collections::HashMap;
use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt;
use std::path::PathBuf;

use windows::Win32::System::SystemServices::{
    FILE_CASE_SENSITIVE_SEARCH, FILE_DAX_VOLUME, FILE_NAMED_STREAMS, FILE_PERSISTENT_ACLS,
    FILE_READ_ONLY_VOLUME, FILE_SUPPORTS_ENCRYPTION, FILE_SUPPORTS_EXTENDED_ATTRIBUTES,
    FILE_SUPPORTS_HARD_LINKS, FILE_SUPPORTS_INTEGRITY_STREAMS, FILE_SUPPORTS_REPARSE_POINTS,
    FILE_SUPPORTS_SPARSE_FILES, FILE_SUPPORTS_USN_JOURNAL, FILE_VOLUME_IS_COMPRESSED,
};

use crate::sys::ffi::disk::{
    get_volume_guid_paths, get_volume_information, get_volume_path_names_for_volume_name,
    open_volume,
};
use crate::sys::ffi::disk_details::{
    open_physical_drive, storage_device_info, storage_device_number, storage_health_status,
};
use crate::{DiskHealth, DiskKind, Partition};

use super::DiskInner;

#[derive(Clone, Debug)]
struct VolumeInfo {
    device: PathBuf,
    mount_point: Option<PathBuf>,
    file_system: Option<String>,
    mount_options: Vec<String>,
    read_only: bool,
}

pub(crate) fn mount_options(inner: &DiskInner) -> Vec<String> {
    mount_option_names(inner.volume_flags, inner.is_read_only)
}

fn mount_option_names(flags: u32, read_only: bool) -> Vec<String> {
    let mut options = Vec::new();
    let mut push = |enabled: bool, name: &str| {
        if enabled {
            options.push(name.to_owned());
        }
    };
    push(read_only || flags & FILE_READ_ONLY_VOLUME != 0, "read_only");
    push(flags & FILE_VOLUME_IS_COMPRESSED != 0, "compressed");
    push(flags & FILE_NAMED_STREAMS != 0, "named_streams");
    push(flags & FILE_PERSISTENT_ACLS != 0, "persistent_acls");
    push(flags & FILE_CASE_SENSITIVE_SEARCH != 0, "case_sensitive");
    push(flags & FILE_SUPPORTS_REPARSE_POINTS != 0, "reparse_points");
    push(flags & FILE_SUPPORTS_SPARSE_FILES != 0, "sparse_files");
    push(flags & FILE_SUPPORTS_ENCRYPTION != 0, "supports_encryption");
    push(flags & FILE_SUPPORTS_HARD_LINKS != 0, "hard_links");
    push(
        flags & FILE_SUPPORTS_EXTENDED_ATTRIBUTES != 0,
        "extended_attributes",
    );
    push(flags & FILE_SUPPORTS_USN_JOURNAL != 0, "usn_journal");
    push(
        flags & FILE_SUPPORTS_INTEGRITY_STREAMS != 0,
        "integrity_streams",
    );
    push(flags & FILE_DAX_VOLUME != 0, "dax");
    options
}

pub(crate) fn health(inner: &DiskInner) -> Option<DiskHealth> {
    let handle = open_volume(&inner.device_path)?;
    let mut health = DiskHealth::default();

    if let Some(info) = storage_device_info(&handle) {
        health.model = info.model;
        health.serial = info.serial;
        health.firmware = info.firmware;
    }
    if let Some(healthy) = storage_health_status(&handle) {
        health.healthy = Some(healthy);
    }
    let mut predict_failure = false;
    if let Some((predicted, vendor)) = crate::sys::ffi::disk_details::predict_failure(&handle) {
        predict_failure = predicted;
        if health.healthy.is_none() {
            health.healthy = Some(!predicted);
        }
        merge(
            &mut health,
            parse_ata_smart(&vendor, inner.kind() == DiskKind::SSD),
        );
    }
    // A positive SMART prediction must win over a generic "healthy" status.
    if predict_failure {
        health.healthy = Some(false);
    }

    let nvme = crate::sys::ffi::disk_details::nvme_health_log(&handle).or_else(|| {
        inner
            .disk_number
            .and_then(open_physical_drive)
            .and_then(|handle| crate::sys::ffi::disk_details::nvme_health_log(&handle))
    });
    if let Some(log) = nvme {
        merge(&mut health, parse_nvme_health(&log));
    }

    (health != DiskHealth::default()).then_some(health)
}

fn merge(target: &mut DiskHealth, source: DiskHealth) {
    // Be conservative: a negative health signal from any source wins.
    target.healthy = match (target.healthy, source.healthy) {
        (Some(false), _) | (_, Some(false)) => Some(false),
        (Some(true), _) | (_, Some(true)) => Some(true),
        _ => None,
    };
    target.temperature_celsius = source.temperature_celsius.or(target.temperature_celsius);
    target.wear_level_percent = source.wear_level_percent.or(target.wear_level_percent);
    target.power_on_hours = source.power_on_hours.or(target.power_on_hours);
    target.reallocated_sectors = source.reallocated_sectors.or(target.reallocated_sectors);
    target.pending_sectors = source.pending_sectors.or(target.pending_sectors);
    target.media_errors = source.media_errors.or(target.media_errors);
    if source.model.is_some() {
        target.model = source.model;
    }
    if source.serial.is_some() {
        target.serial = source.serial;
    }
    if source.firmware.is_some() {
        target.firmware = source.firmware;
    }
}

fn ata_raw48(entry: &[u8]) -> u64 {
    let mut bytes = [0u8; 8];
    bytes[..6].copy_from_slice(&entry[5..11]);
    u64::from_le_bytes(bytes)
}

fn ata_attribute(data: &[u8], id: u8) -> Option<&[u8]> {
    (0..30).find_map(|index| {
        let offset = 2 + index * 12;
        (data.get(offset).copied() == Some(id))
            .then(|| data.get(offset..offset + 12))
            .flatten()
    })
}

fn parse_ata_smart(data: &[u8], is_ssd: bool) -> DiskHealth {
    let temperature = ata_attribute(data, 194)
        .or_else(|| ata_attribute(data, 190))
        .map(|entry| entry[5])
        .filter(|value| (1..=127).contains(value))
        .map(f32::from);
    let power_on_hours = ata_attribute(data, 9).map(|entry| ata_raw48(entry) & 0x00ff_ffff);
    let reallocated_sectors = ata_attribute(data, 5).map(|entry| ata_raw48(entry) & 0xffff);
    let pending_sectors = ata_attribute(data, 197).map(ata_raw48);
    let media_errors = ata_attribute(data, 198)
        .or_else(|| ata_attribute(data, 187))
        .map(ata_raw48);
    let wear_level_percent = is_ssd
        .then(|| ata_attribute(data, 231).map(|entry| entry[3]))
        .flatten()
        .filter(|value| *value <= 100)
        .map(|value| f32::from(100 - value));
    DiskHealth {
        healthy: Some(pending_sectors.unwrap_or(0) == 0 && media_errors.unwrap_or(0) == 0),
        temperature_celsius: temperature,
        wear_level_percent,
        power_on_hours,
        reallocated_sectors,
        pending_sectors,
        media_errors,
        ..DiskHealth::default()
    }
}

fn parse_nvme_health(data: &[u8]) -> DiskHealth {
    if data.len() < 176 {
        return DiskHealth::default();
    }
    let critical_warning = data[0];
    let kelvin = u16::from_le_bytes([data[1], data[2]]);
    let percent_used = data[5] as f32;
    let power_on_hours = u128::from_le_bytes(data[128..144].try_into().unwrap_or_default())
        .min(u64::MAX as u128) as u64;
    let media_errors = u128::from_le_bytes(data[160..176].try_into().unwrap_or_default())
        .min(u64::MAX as u128) as u64;
    DiskHealth {
        healthy: Some(critical_warning & 0x1f == 0),
        temperature_celsius: (kelvin != 0).then_some(f32::from(kelvin) - 273.15),
        wear_level_percent: Some(percent_used),
        power_on_hours: Some(power_on_hours),
        media_errors: Some(media_errors),
        ..DiskHealth::default()
    }
}

pub(crate) fn partitions_for(inner: &DiskInner) -> Vec<Partition> {
    if inner.is_optical {
        return Vec::new();
    }
    let Some(disk_number) = inner.disk_number else {
        return Vec::new();
    };
    all_partitions_with_disk()
        .into_iter()
        .filter(|(disk, _)| *disk == disk_number)
        .map(|(_, partition)| partition)
        .collect()
}

pub(crate) fn partitions() -> Vec<Partition> {
    all_partitions_with_disk()
        .into_iter()
        .map(|(_, partition)| partition)
        .collect()
}

fn all_partitions_with_disk() -> Vec<(u32, Partition)> {
    let volumes = mounted_volumes();
    let mut disk_numbers = volumes.keys().map(|(disk, _)| *disk).collect::<Vec<_>>();
    disk_numbers.sort_unstable();
    disk_numbers.dedup();
    if disk_numbers.is_empty() {
        return Vec::new();
    }

    let per_disk = crate::sys::parallel::map(disk_numbers, |disk_number| {
        let Some(handle) = open_physical_drive(disk_number) else {
            return Vec::new();
        };
        let mut partitions = Vec::new();
        for layout in crate::sys::ffi::disk_details::drive_layout(&handle) {
            let volume = volumes.get(&(disk_number, layout.number));
            let mount_options = volume
                .map(|volume| volume.mount_options.clone())
                .unwrap_or_default();
            let read_only = layout.read_only || volume.is_some_and(|volume| volume.read_only);
            let device = volume
                .map(|volume| volume.device.clone())
                .unwrap_or_else(|| PathBuf::from(format!(r"\\.\PhysicalDrive{disk_number}")));
            partitions.push((
                disk_number,
                Partition {
                    name: format!("PhysicalDrive{disk_number}Partition{}", layout.number),
                    device,
                    parent: Some(format!("PhysicalDrive{disk_number}")),
                    number: Some(layout.number),
                    start_sector: Some(layout.start_offset / 512),
                    size_bytes: layout.length,
                    read_only,
                    mount_point: volume.and_then(|volume| volume.mount_point.clone()),
                    file_system: volume.and_then(|volume| volume.file_system.clone()),
                    mount_options,
                },
            ));
        }
        partitions
    });
    per_disk.into_iter().flatten().collect()
}

fn mounted_volumes() -> HashMap<(u32, u32), VolumeInfo> {
    let mut volumes = HashMap::new();
    for volume_name in get_volume_guid_paths() {
        let Some(device_path) = volume_device_path(&volume_name) else {
            continue;
        };
        let Some(handle) = open_volume(&device_path) else {
            sinf_debug!("mounted_volumes: open_volume failed for {device_path:?}");
            continue;
        };
        let Some(number) = storage_device_number(&handle) else {
            sinf_debug!("mounted_volumes: storage_device_number failed for {volume_name:?}");
            continue;
        };
        let Some((_, file_system, read_only, flags)) = get_volume_information(&volume_name) else {
            continue;
        };
        let mount_point = get_volume_path_names_for_volume_name(&volume_name)
            .into_iter()
            .find(|path| path.len() > 1)
            .map(|path| PathBuf::from(OsString::from_wide(&path[..path.len().saturating_sub(1)])));
        let device = PathBuf::from(OsString::from_wide(
            &device_path[..device_path.len().saturating_sub(1)],
        ));
        volumes.insert(
            (number.device_number, number.partition_number),
            VolumeInfo {
                device,
                mount_point,
                file_system: (!file_system.is_empty())
                    .then(|| file_system.to_string_lossy().into_owned()),
                mount_options: mount_option_names(flags, read_only),
                read_only,
            },
        );
    }
    volumes
}

fn volume_device_path(volume_name: &[u16]) -> Option<Vec<u16>> {
    let len = volume_name.iter().position(|&value| value == 0)?;
    // `len` points at the NUL; remove the trailing backslash of the volume
    // GUID path, then add the NUL back.
    let path = volume_name.get(..len.saturating_sub(1))?;
    let mut path = path.to_vec();
    path.push(0);
    Some(path)
}

#[cfg(test)]
mod tests {
    use super::{mount_option_names, parse_ata_smart, parse_nvme_health};
    use windows::Win32::System::SystemServices::{
        FILE_READ_ONLY_VOLUME, FILE_VOLUME_IS_COMPRESSED,
    };

    fn set_attribute(data: &mut [u8], index: usize, id: u8, current: u8, raw: [u8; 6]) {
        let offset = 2 + index * 12;
        data[offset] = id;
        data[offset + 3] = current;
        data[offset + 5..offset + 11].copy_from_slice(&raw);
    }

    #[test]
    fn parses_ata_smart_attributes() {
        let mut data = [0u8; 512];
        set_attribute(&mut data, 0, 194, 100, [35, 0, 0, 0, 0, 0]);
        set_attribute(&mut data, 1, 9, 100, [210, 4, 0, 0, 0, 0]);
        set_attribute(&mut data, 2, 5, 100, [2, 0, 0, 0, 0, 0]);
        set_attribute(&mut data, 3, 197, 100, [0, 0, 0, 0, 0, 0]);
        set_attribute(&mut data, 4, 198, 100, [0, 0, 0, 0, 0, 0]);
        set_attribute(&mut data, 5, 231, 90, [0, 0, 0, 0, 0, 0]);

        let health = parse_ata_smart(&data, true);
        assert_eq!(health.healthy, Some(true));
        assert_eq!(health.temperature_celsius, Some(35.0));
        assert_eq!(health.power_on_hours, Some(1234));
        assert_eq!(health.reallocated_sectors, Some(2));
        assert_eq!(health.wear_level_percent, Some(10.0));
    }

    #[test]
    fn parses_nvme_health_log() {
        let mut data = [0u8; 512];
        data[1..3].copy_from_slice(&300u16.to_le_bytes());
        data[5] = 12;
        data[128..144].copy_from_slice(&1234u128.to_le_bytes());
        data[160..176].copy_from_slice(&3u128.to_le_bytes());
        let health = parse_nvme_health(&data);
        assert_eq!(health.healthy, Some(true));
        assert_eq!(health.wear_level_percent, Some(12.0));
        assert_eq!(health.power_on_hours, Some(1234));
        assert_eq!(health.media_errors, Some(3));

        data[0] = 0x04;
        assert_eq!(parse_nvme_health(&data).healthy, Some(false));
    }

    #[test]
    fn maps_volume_flags_to_mount_options() {
        let options = mount_option_names(FILE_READ_ONLY_VOLUME | FILE_VOLUME_IS_COMPRESSED, false);
        assert!(options.contains(&"read_only".to_owned()));
        assert!(options.contains(&"compressed".to_owned()));
        assert!(mount_option_names(0, true).contains(&"read_only".to_owned()));
    }
}
