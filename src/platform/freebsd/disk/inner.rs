use super::DiskInner;
use super::io::refresh_disk_io;
use crate::DiskRefreshKind;
use crate::sys::ffi::disk;

pub(super) fn refresh_disk(disk: &mut DiskInner, refresh_kind: DiskRefreshKind) -> bool {
    if refresh_kind.storage()
        && let Some(values) = disk::statvfs(&disk.c_mount_point)
    {
        disk.total_space = values.total_space;
        disk.available_space = values.available_space;
        disk.is_read_only = values.is_read_only;
    }

    if refresh_kind.io_usage() {
        refresh_disk_io(&mut [disk]);
    }

    true
}
