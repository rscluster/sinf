use objc2_core_foundation::{
    kCFURLVolumeAvailableCapacityForImportantUsageKey, kCFURLVolumeAvailableCapacityKey,
    kCFURLVolumeIsBrowsableKey, kCFURLVolumeIsEjectableKey, kCFURLVolumeIsInternalKey,
    kCFURLVolumeIsLocalKey, kCFURLVolumeIsRemovableKey, kCFURLVolumeNameKey,
    kCFURLVolumeTotalCapacityKey, kCFURLVolumeUUIDStringKey,
};

use crate::sys::ffi::disk::{self, VolumeUrl};
use crate::{Disk, DiskRefreshKind};

use super::new::new_disk;

pub(super) fn get_list(container: &mut Vec<Disk>, refresh_kind: DiskRefreshKind) {
    let raw_disks = disk::stat_list();

    // At most 9 properties are queried currently.
    let mut properties = Vec::with_capacity(10);
    // "Mandatory" information.
    properties.push(kCFURLVolumeNameKey);
    properties.push(kCFURLVolumeIsBrowsableKey);
    properties.push(kCFURLVolumeUUIDStringKey);

    // Removability.
    properties.push(kCFURLVolumeIsEjectableKey);
    properties.push(kCFURLVolumeIsRemovableKey);
    properties.push(kCFURLVolumeIsInternalKey);

    if refresh_kind.storage() {
        properties.push(kCFURLVolumeTotalCapacityKey);
        properties.push(kCFURLVolumeAvailableCapacityForImportantUsageKey);
        properties.push(kCFURLVolumeAvailableCapacityKey);
    }

    if !refresh_kind.network() {
        properties.push(kCFURLVolumeIsLocalKey);
    }

    // Build the list of disk properties to fetch.
    let requested_properties = match disk::build_requested_properties(&properties) {
        Some(properties) => properties,
        None => {
            sinf_debug!("failed to create volume key list");
            return;
        }
    };

    for c_disk in raw_disks {
        let volume_url = match VolumeUrl::from_mount_point(&c_disk.mount_point) {
            Some(url) => url,
            None => {
                sinf_debug!("getfsstat returned incompatible paths");
                continue;
            }
        };

        let prop_dict = match disk::get_disk_properties(volume_url.as_url(), &requested_properties)
        {
            Some(props) => props,
            None => continue,
        };

        // Future note: `kCFURLVolumeIsBrowsableKey` differs from the `kCFURLEnumeratorSkipInvisibles` option of `CFURLEnumeratorOptions`.
        let browsable =
            disk::get_bool_value(&prop_dict, kCFURLVolumeIsBrowsableKey).unwrap_or_default();

        // Do not return invisible "disks".
        if !browsable {
            continue;
        }

        // When `refresh_kind.network()` is true, `kCFURLVolumeIsLocalKey` is not added to `properties`, so `prop_dict` does not contain it and this is `None`.
        let local_or_network_enabled =
            disk::get_bool_value(&prop_dict, kCFURLVolumeIsLocalKey).unwrap_or(true);

        if !local_or_network_enabled {
            continue;
        }

        let mount_point = c_disk.mount_point.clone();
        let uuid = mount_point.clone().into_os_string();

        let disk = container.iter_mut().find(|d| d.inner.uuid == uuid);
        if let Some(disk) = new_disk(
            disk,
            mount_point,
            volume_url,
            c_disk,
            &prop_dict,
            refresh_kind,
            uuid,
        ) {
            container.push(disk);
        }
    }
}
