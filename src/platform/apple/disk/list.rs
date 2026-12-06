use crate::sys::ffi::disk::{self, VolumeProperties, VolumeUrl};
use crate::{Disk, DiskRefreshKind};

use super::new::new_disk;

pub(super) fn get_list(container: &mut Vec<Disk>, refresh_kind: DiskRefreshKind) {
    let raw_disks = disk::stat_list();
    container.reserve(raw_disks.len().saturating_sub(container.len()));

    for c_disk in raw_disks {
        // Skip network mounts before creating any CoreFoundation objects or querying
        // remote properties, which can block on stale mounts.
        if !refresh_kind.network() && !c_disk.is_local {
            continue;
        }

        let volume_url = match VolumeUrl::from_mount_point(&c_disk.mount_point) {
            Some(url) => url,
            None => {
                sinf_debug!("getfsstat returned incompatible paths");
                continue;
            }
        };

        let properties = match VolumeProperties::fetch_list(&volume_url, refresh_kind.storage()) {
            Some(properties) => properties,
            None => continue,
        };

        // Future note: `kCFURLVolumeIsBrowsableKey` differs from the `kCFURLEnumeratorSkipInvisibles` option of `CFURLEnumeratorOptions`.
        // Do not return invisible "disks".
        if !properties.is_browsable().unwrap_or_default() {
            continue;
        }

        let disk = container
            .iter_mut()
            .find(|d| d.inner.uuid.as_os_str() == c_disk.mount_point.as_os_str());
        if let Some(disk) = new_disk(disk, c_disk, volume_url, &properties, refresh_kind) {
            container.push(disk);
        }
    }
}
