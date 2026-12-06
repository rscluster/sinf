use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt;

use crate::sys::ffi::disk::{
    DriveType, drive_type, get_logical_drive_strings, get_volume_guid_paths,
    get_volume_information, get_volume_path_names_for_volume_name, get_volume_serial_number,
};
use crate::{Disk, DiskIo, DiskKind, DiskRefreshKind};

use super::DiskInner;

pub(crate) fn get_list(
    disks: &mut Vec<Disk>,
    remove_not_listed_disks: bool,
    refreshes: DiskRefreshKind,
) {
    get_local_volumes(disks, refreshes);
    if refreshes.network() {
        get_remote_volumes(disks, refreshes);
    }

    if remove_not_listed_disks {
        disks.retain_mut(|disk| {
            if !disk.inner.updated {
                return false;
            }
            disk.inner.updated = false;
            true
        });
    } else {
        for c in disks.iter_mut() {
            c.inner.updated = false;
        }
    }
}

struct LocalVolume {
    name: OsString,
    file_system: OsString,
    is_removable: bool,
    is_read_only: bool,
    is_optical: bool,
    device_path: Vec<u16>,
    volume_flags: u32,
    mount_paths: Vec<Vec<u16>>,
}

fn get_local_volumes(disks: &mut Vec<Disk>, refreshes: DiskRefreshKind) {
    let volumes = crate::sys::parallel::map(get_volume_guid_paths(), |volume_name| {
        let mount_paths = get_volume_path_names_for_volume_name(&volume_name[..]);
        if mount_paths.is_empty() {
            return None;
        }

        let (is_local, is_removable, is_optical) = match drive_type(&volume_name) {
            DriveType::Fixed => (true, false, false),
            DriveType::Removable => (true, true, false),
            DriveType::Cdrom => (true, true, true),
            _ => (false, false, false),
        };
        if !is_local {
            return None;
        }

        let (name, file_system, is_read_only, volume_flags) = get_volume_information(&volume_name)?;

        // The device path is the volume name without the trailing backslash.
        let device_path = volume_name[..volume_name.len().saturating_sub(2)]
            .iter()
            .copied()
            .chain([0])
            .collect::<Vec<_>>();

        Some(LocalVolume {
            name,
            file_system,
            is_removable,
            is_read_only,
            is_optical,
            device_path,
            volume_flags,
            mount_paths,
        })
    });

    for volume in volumes.into_iter().flatten() {
        for mount_path in volume.mount_paths {
            if let Some(disk) = disks.iter_mut().find(|d| {
                d.inner.mount_point == mount_path && d.inner.file_system == volume.file_system
            }) {
                disk.refresh_specifics(refreshes);
                disk.inner.updated = true;
                continue;
            }

            // FIXME: replace with `std::os::windows::fs::MetadataExt::volume_serial_number` once it is stable: https://github.com/rust-lang/rust/issues/63010
            let volume_serial_number = get_volume_serial_number(&mount_path);

            let s_mount_point =
                OsString::from_wide(&mount_path[..mount_path.len().saturating_sub(1)]);

            disks
                .push_mut(new_disk(
                    DiskKind::Unknown(-1),
                    volume.name.clone(),
                    volume_serial_number,
                    volume.file_system.clone(),
                    mount_path,
                    s_mount_point,
                    volume.is_removable,
                    volume.is_read_only,
                    volume.is_optical,
                    volume.device_path.clone(),
                    volume.volume_flags,
                ))
                .refresh_specifics(refreshes);
        }
    }
}

fn get_remote_volumes(disks: &mut Vec<Disk>, refreshes: DiskRefreshKind) {
    for mount_path in get_logical_drive_strings() {
        if drive_type(&mount_path) != DriveType::Remote {
            continue;
        }

        let Some((name, file_system, is_read_only, volume_flags)) =
            get_volume_information(&mount_path)
        else {
            continue;
        };

        // `CreateFileW` expects `device_path` in the form `\\.\${local_path}`, without a trailing backslash.
        let device_path = r"\\.\"
            .encode_utf16()
            .chain(
                mount_path[..mount_path.len().saturating_sub(2)]
                    .iter()
                    .copied(),
            )
            .chain([0])
            .collect::<Vec<_>>();

        if let Some(disk) = disks
            .iter_mut()
            .find(|d| d.inner.mount_point == mount_path && d.inner.file_system == file_system)
        {
            disk.refresh_specifics(refreshes);
            disk.inner.updated = true;
            continue;
        }

        // FIXME: replace with `std::os::windows::fs::MetadataExt::volume_serial_number` when stable https://github.com/rust-lang/rust/issues/63010
        let volume_serial_number = get_volume_serial_number(&mount_path);

        let s_mount_point = OsString::from_wide(&mount_path[..mount_path.len().saturating_sub(1)]);

        disks
            .push_mut(new_disk(
                DiskKind::Network,
                name,
                volume_serial_number,
                file_system,
                mount_path,
                s_mount_point,
                true,
                is_read_only,
                false,
                device_path,
                volume_flags,
            ))
            .refresh_specifics(refreshes);
    }
}

#[allow(clippy::too_many_arguments)]
fn new_disk(
    type_: DiskKind,
    name: OsString,
    volume_serial_number: Option<u32>,
    file_system: OsString,
    mount_point: Vec<u16>,
    s_mount_point: OsString,
    is_removable: bool,
    is_read_only: bool,
    is_optical: bool,
    device_path: Vec<u16>,
    volume_flags: u32,
) -> Disk {
    Disk {
        inner: DiskInner {
            type_,
            name,
            volume_serial_number,
            file_system,
            mount_point,
            s_mount_point,
            total_space: 0,
            available_space: 0,
            is_removable,
            is_read_only,
            is_optical,
            device_path,
            disk_number: None,
            partition_number: None,
            volume_flags,
            io: DiskIo::default(),
            old_written_bytes: 0,
            old_read_bytes: 0,
            written_bytes: 0,
            read_bytes: 0,
            updated: true,
        },
    }
}
