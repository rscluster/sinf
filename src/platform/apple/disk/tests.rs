use std::collections::BTreeMap;
use std::ffi::OsString;
use std::os::unix::fs::MetadataExt;
use std::path::PathBuf;

use super::*;
use crate::Disks;
use crate::sys::ffi::disk::{self, VolumeProperties, VolumeUrl};

#[derive(Debug, PartialEq, Eq)]
struct Entry {
    name: OsString,
    file_system: OsString,
    total_space: u64,
    available_space: u64,
    is_removable: bool,
    is_read_only: bool,
    id: Option<u64>,
    kind: DiskKind,
}

fn reference(storage: bool, fast: bool) -> BTreeMap<PathBuf, Entry> {
    let mut entries = BTreeMap::new();
    for c_disk in disk::stat_list() {
        if !c_disk.is_local {
            continue;
        }
        let Some(volume_url) = VolumeUrl::from_mount_point(&c_disk.mount_point) else {
            continue;
        };
        let props = if storage && fast {
            let Some(base) = VolumeProperties::fetch_list(&volume_url, false) else {
                continue;
            };
            if !base.is_browsable().unwrap_or_default() {
                continue;
            }
            base
        } else {
            let Some(props) = VolumeProperties::fetch_list(&volume_url, storage) else {
                continue;
            };
            if !props.is_browsable().unwrap_or_default() {
                continue;
            }
            props
        };
        let capacities = if storage && fast {
            VolumeProperties::fetch_fast_capacities(&volume_url).map(|p| p.capacities())
        } else if storage {
            Some(props.capacities())
        } else {
            None
        };
        if storage && capacities.is_none() {
            continue;
        }
        let Some(name) = props.name() else {
            continue;
        };
        let is_removable = props.is_ejectable().unwrap_or(false)
            || props.is_removable().unwrap_or(false)
            || !props.is_internal().unwrap_or_default();
        let capacities = capacities.unwrap_or_default();
        let (total_space, available_space) = (
            capacities.total.unwrap_or(0),
            capacities.available.unwrap_or(0),
        );
        let id = std::fs::metadata(&c_disk.mount_point)
            .ok()
            .map(|metadata| metadata.dev());
        entries.insert(
            c_disk.mount_point,
            Entry {
                name: OsString::from(name),
                file_system: c_disk.file_system,
                total_space,
                available_space,
                is_removable,
                is_read_only: c_disk.is_read_only,
                id,
                kind: DiskKind::Unknown(-1),
            },
        );
    }
    entries
}

fn actual(storage: bool, fast: bool) -> BTreeMap<PathBuf, Entry> {
    let refresh = if storage {
        DiskRefreshKind::nothing().with_storage()
    } else {
        DiskRefreshKind::nothing()
    };
    let refresh = if fast {
        refresh.with_fast_storage()
    } else {
        refresh
    };
    Disks::new_with_refreshed_list_specifics(refresh)
        .expect("disks")
        .iter()
        .map(|disk| {
            (
                disk.mount_point().to_path_buf(),
                Entry {
                    name: disk.name().to_os_string(),
                    file_system: disk.file_system().to_os_string(),
                    total_space: disk.total_space(),
                    available_space: disk.available_space(),
                    is_removable: disk.is_removable(),
                    is_read_only: disk.is_read_only(),
                    id: disk.id(),
                    kind: disk.kind(),
                },
            )
        })
        .collect()
}

#[test]
fn optimized_list_preserves_all_volume_fields() {
    const CAPACITY_TOLERANCE: u64 = 1024 * 1024 * 1024;
    for (storage, fast) in [(false, false), (false, true), (true, false), (true, true)] {
        let actual = actual(storage, fast);
        let reference = reference(storage, fast);
        assert_eq!(actual.len(), reference.len());
        assert_eq!(
            actual.keys().collect::<Vec<_>>(),
            reference.keys().collect::<Vec<_>>()
        );
        for (mount, expected) in &reference {
            let got = &actual[mount];
            assert_eq!(got.name, expected.name);
            assert_eq!(got.file_system, expected.file_system);
            assert_eq!(got.total_space, expected.total_space);
            assert_eq!(got.is_removable, expected.is_removable);
            assert_eq!(got.is_read_only, expected.is_read_only);
            assert_eq!(got.id, expected.id);
            assert_eq!(got.kind, expected.kind);
            assert!(
                got.available_space.abs_diff(expected.available_space) <= CAPACITY_TOLERANCE,
                "{mount:?}: actual={} reference={}",
                got.available_space,
                expected.available_space
            );
        }
    }
}
