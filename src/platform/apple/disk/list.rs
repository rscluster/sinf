use crate::sys::ffi::disk::{self, VolumeProperties, VolumeUrl};
use crate::{Disk, DiskRefreshKind};

use super::new::new_disk;

#[cfg(target_os = "macos")]
use std::path::Path;

use crate::sys::ffi::disk::VolumeCapacities;

pub(super) fn get_list(container: &mut Vec<Disk>, refresh_kind: DiskRefreshKind) {
    #[cfg(target_os = "macos")]
    get_list_macos(container, refresh_kind);
    #[cfg(not(target_os = "macos"))]
    get_list_other(container, refresh_kind);
}

fn push_disk(
    container: &mut Vec<Disk>,
    c_disk: disk::DiskStat,
    volume_url: VolumeUrl,
    properties: &VolumeProperties,
    capacities: VolumeCapacities,
    refresh_kind: DiskRefreshKind,
) {
    let disk = container
        .iter_mut()
        .find(|d| d.inner.uuid.as_os_str() == c_disk.mount_point.as_os_str());
    if let Some(disk) = new_disk(
        disk,
        c_disk,
        volume_url,
        properties,
        capacities,
        refresh_kind,
    ) {
        container.push(disk);
    }
}

#[cfg(target_os = "macos")]
fn get_list_macos(container: &mut Vec<Disk>, refresh_kind: DiskRefreshKind) {
    use std::collections::HashMap;
    use std::os::unix::fs::MetadataExt;

    fn capacities(
        mount_point: &Path,
        volume_url: &VolumeUrl,
        fast_storage: bool,
        cache: &mut HashMap<u64, VolumeCapacities>,
    ) -> Option<VolumeCapacities> {
        let device = std::fs::metadata(mount_point).ok().map(|m| m.dev());
        if let Some(device) = device
            && let Some(cached) = cache.get(&device)
        {
            return Some(*cached);
        }

        let props = if fast_storage {
            VolumeProperties::fetch_fast_capacities(volume_url)?
        } else {
            VolumeProperties::fetch_capacities(volume_url)?
        };
        let capacities = props.capacities();
        if let Some(device) = device {
            cache.insert(device, capacities);
        }
        Some(capacities)
    }

    let raw_disks = disk::stat_list();
    container.reserve(raw_disks.len().saturating_sub(container.len()));
    let mut capacity_cache = HashMap::new();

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

        // Cheap base keys first: capacity keys are expensive and hidden mounts are common.
        let properties = match VolumeProperties::fetch_list(&volume_url, false) {
            Some(properties) => properties,
            None => continue,
        };

        // Future note: `kCFURLVolumeIsBrowsableKey` differs from the `kCFURLEnumeratorSkipInvisibles` option of `CFURLEnumeratorOptions`.
        // Do not return invisible "disks".
        if !properties.is_browsable().unwrap_or_default() {
            continue;
        }

        let capacities = if refresh_kind.storage() {
            match capacities(
                &c_disk.mount_point,
                &volume_url,
                refresh_kind.fast_storage(),
                &mut capacity_cache,
            ) {
                Some(capacities) => capacities,
                None => continue,
            }
        } else {
            VolumeCapacities::default()
        };

        push_disk(
            container,
            c_disk,
            volume_url,
            &properties,
            capacities,
            refresh_kind,
        );
    }
}

#[cfg(not(target_os = "macos"))]
fn get_list_other(container: &mut Vec<Disk>, refresh_kind: DiskRefreshKind) {
    let raw_disks = disk::stat_list();
    container.reserve(raw_disks.len().saturating_sub(container.len()));

    for c_disk in raw_disks {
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

        let capacities = if refresh_kind.storage() {
            properties.capacities()
        } else {
            VolumeCapacities::default()
        };
        push_disk(
            container,
            c_disk,
            volume_url,
            &properties,
            capacities,
            refresh_kind,
        );
    }
}
