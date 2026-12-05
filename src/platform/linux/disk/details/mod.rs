mod health;
mod mounts;
mod smart;

use std::fs;
use std::path::Path;

use crate::InodeUsage;

pub(crate) use self::health::health;
pub(crate) use self::mounts::{mount_options, partitions, partitions_for};

fn read(path: impl AsRef<Path>) -> Option<String> {
    fs::read_to_string(path).ok()
}

fn read_trim(path: impl AsRef<Path>) -> Option<String> {
    read(path)
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
}

pub(crate) fn inodes(mount_point: &Path) -> Option<InodeUsage> {
    let (total, free) = crate::sys::ffi::statvfs_inodes(mount_point)?;
    Some(InodeUsage {
        total,
        free,
        used: total.saturating_sub(free),
    })
}
