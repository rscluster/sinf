use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::Partition;

use super::super::DiskInner;
use super::super::helpers::get_actual_device_name;
use super::{read, read_trim};

const SYSFS_BLOCK: &str = "/sys/class/block";

type MountIndex<'a> = HashMap<&'a str, usize>;

fn unescape_mount(value: &str) -> String {
    value
        .replace("\\134", "\\")
        .replace("\\040", " ")
        .replace("\\011", "\t")
        .replace("\\012", "\n")
}

pub(super) struct MountEntry {
    pub(super) device: String,
    pub(super) file_system: String,
    pub(super) options: Vec<String>,
}

pub(super) fn mount_entries() -> Vec<(PathBuf, MountEntry)> {
    let Some(content) = read("/proc/self/mounts").or_else(|| read("/proc/mounts")) else {
        return Vec::new();
    };
    content
        .lines()
        .filter_map(|line| {
            let mut fields = line.split_whitespace();
            let device = fields.next()?;
            let mount_point = PathBuf::from(unescape_mount(fields.next()?));
            let file_system = fields.next()?.to_owned();
            let options = fields
                .next()
                .map(|options| options.split(',').map(str::to_owned).collect())
                .unwrap_or_default();
            Some((
                mount_point,
                MountEntry {
                    device: device.to_owned(),
                    file_system,
                    options,
                },
            ))
        })
        .collect()
}

fn mount_index(entries: &[(PathBuf, MountEntry)]) -> MountIndex<'_> {
    let mut index = HashMap::new();
    for (position, (_, entry)) in entries.iter().enumerate() {
        if let Some(name) = Path::new(&entry.device)
            .file_name()
            .and_then(|value| value.to_str())
        {
            index.entry(name).or_insert(position);
        }
    }
    index
}

pub(super) fn block_path(name: &str) -> PathBuf {
    Path::new(SYSFS_BLOCK).join(name)
}

pub(super) fn parent_device(name: &str) -> Option<String> {
    let path = block_path(name).canonicalize().ok()?;
    if !path.join("partition").exists() {
        return Some(name.to_owned());
    }
    path.parent()?
        .file_name()
        .and_then(|name| name.to_str())
        .map(str::to_owned)
}

fn partition_parent(path: &Path) -> Option<String> {
    path.canonicalize()
        .ok()?
        .parent()?
        .file_name()?
        .to_str()
        .map(str::to_owned)
}

fn partition_from_entry(
    entry: &fs::DirEntry,
    mounts: &[(PathBuf, MountEntry)],
    mount_index: &MountIndex<'_>,
    filter: Option<&str>,
) -> Option<Partition> {
    let name = entry.file_name().to_str()?.to_owned();
    let path = entry.path();
    if !path.join("partition").exists() {
        return None;
    }
    let parent = partition_parent(&path);
    if filter.is_some_and(|filter| parent.as_deref() != Some(filter) && name.as_str() != filter) {
        return None;
    }
    let size = read_trim(path.join("size"))
        .and_then(|value| value.parse::<u64>().ok())
        .unwrap_or(0)
        .saturating_mul(512);
    let number = read_trim(path.join("partition")).and_then(|value| value.parse().ok());
    let start_sector = read_trim(path.join("start")).and_then(|value| value.parse().ok());
    let read_only = read_trim(path.join("ro")).is_some_and(|value| value == "1");
    let mount = mount_index
        .get(name.as_str())
        .map(|&position| &mounts[position]);
    Some(Partition {
        name: name.clone(),
        device: PathBuf::from("/dev").join(&name),
        parent,
        number,
        start_sector,
        size_bytes: size,
        read_only,
        mount_point: mount.map(|(point, _)| point.clone()),
        file_system: mount.map(|(_, entry)| entry.file_system.clone()),
        mount_options: mount
            .map(|(_, entry)| entry.options.clone())
            .unwrap_or_default(),
    })
}

#[cfg(feature = "multithread")]
fn collect_entries(
    entries: Vec<fs::DirEntry>,
    mounts: &[(PathBuf, MountEntry)],
    mount_index: &MountIndex<'_>,
    filter: Option<&str>,
) -> Vec<Partition> {
    use rayon::iter::{IntoParallelIterator, ParallelIterator};

    if entries.len() < 32 {
        entries
            .into_iter()
            .filter_map(|entry| partition_from_entry(&entry, mounts, mount_index, filter))
            .collect()
    } else {
        entries
            .into_par_iter()
            .filter_map(|entry| partition_from_entry(&entry, mounts, mount_index, filter))
            .collect()
    }
}

#[cfg(not(feature = "multithread"))]
fn collect_entries(
    entries: Vec<fs::DirEntry>,
    mounts: &[(PathBuf, MountEntry)],
    mount_index: &MountIndex<'_>,
    filter: Option<&str>,
) -> Vec<Partition> {
    entries
        .into_iter()
        .filter_map(|entry| partition_from_entry(&entry, mounts, mount_index, filter))
        .collect()
}

fn collect_partitions(filter: Option<&str>) -> Vec<Partition> {
    let Ok(entries) = fs::read_dir(SYSFS_BLOCK) else {
        return Vec::new();
    };
    let mounts = mount_entries();
    let mount_index = mount_index(&mounts);
    let entries = entries.flatten().collect::<Vec<_>>();
    let mut partitions = collect_entries(entries, &mounts, &mount_index, filter);
    partitions.sort_unstable_by(|a, b| a.name.cmp(&b.name));
    partitions
}

pub(crate) fn partitions() -> Vec<Partition> {
    collect_partitions(None)
}

pub(crate) fn partitions_for(inner: &DiskInner) -> Vec<Partition> {
    let name = inner
        .actual_device_name
        .clone()
        .unwrap_or_else(|| get_actual_device_name(&inner.device_name));
    collect_partitions(Some(&name))
}

pub(crate) fn mount_options(mount_point: &Path) -> Vec<String> {
    mount_entries()
        .into_iter()
        .find_map(|(point, entry)| (point == mount_point).then_some(entry.options))
        .unwrap_or_default()
}
