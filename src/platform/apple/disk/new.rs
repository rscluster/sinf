use std::ffi::OsString;
use std::os::unix::fs::MetadataExt;

use crate::sys::ffi::disk::{DiskStat, VolumeProperties, VolumeUrl};
use crate::{Disk, DiskKind, DiskRefreshKind};

use super::DiskInner;

fn is_removable(disk_props: &VolumeProperties) -> bool {
    let ejectable = disk_props.is_ejectable().unwrap_or(false);
    let removable = disk_props.is_removable().unwrap_or(false);
    ejectable || removable || !disk_props.is_internal().unwrap_or_default()
}

pub(super) fn new_disk(
    disk: Option<&mut Disk>,
    c_disk: DiskStat,
    volume_url: VolumeUrl,
    disk_props: &VolumeProperties,
    refresh_kind: DiskRefreshKind,
) -> Option<Disk> {
    let (total_space, available_space) = if refresh_kind.storage() {
        (
            disk_props.total_capacity(),
            disk_props.available_capacity(),
        )
    } else {
        (None, None)
    };

    // Update the existing disk here to avoid another call to get `storage` info.
    if let Some(disk) = disk {
        let disk = &mut disk.inner;
        if let Some(name) = disk_props.name() {
            disk.name = OsString::from(name);
        }
        disk.file_system = c_disk.file_system;
        #[cfg(target_os = "macos")]
        {
            disk.bsd_name = c_disk.bsd_name;
        }
        disk.is_read_only = c_disk.is_read_only;
        disk.is_removable = is_removable(disk_props);
        disk.volume_url = volume_url;
        if let Some(total_space) = total_space {
            disk.total_space = total_space;
        }
        if let Some(available_space) = available_space {
            disk.available_space = available_space;
        }
        disk.refresh_io(refresh_kind);
        disk.refresh_kind(refresh_kind);
        disk.updated = true;
        return None;
    }

    // Note: Because these properties were requested from the system, these property retrievals are not expected to fail.

    let name = disk_props.name().map(OsString::from)?;

    let mount_point = c_disk.mount_point;
    let uuid = mount_point.as_os_str().to_os_string();
    let file_system = c_disk.file_system;

    #[cfg(target_os = "macos")]
    let bsd_name = c_disk.bsd_name;

    // IOKit is available only on the most recent (16+) iOS and iPadOS versions.

    let is_removable = is_removable(disk_props);

    let device_id = std::fs::metadata(mount_point.as_path())
        .ok()
        .map(|metadata| metadata.dev());

    let is_read_only = c_disk.is_read_only;

    let mut disk = DiskInner {
        type_: DiskKind::Unknown(-1),
        name,
        id: device_id,
        #[cfg(target_os = "macos")]
        bsd_name,
        file_system,
        mount_point,
        volume_url,
        total_space: total_space.unwrap_or(0),
        available_space: available_space.unwrap_or(0),
        is_removable,
        is_read_only,
        read_bytes: 0,
        written_bytes: 0,
        old_read_bytes: 0,
        old_written_bytes: 0,
        updated: true,
        uuid,
    };

    disk.refresh_kind(refresh_kind);
    disk.refresh_io(refresh_kind);

    Some(Disk { inner: disk })
}
