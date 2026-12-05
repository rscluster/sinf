use std::ffi::c_char;

use crate::sys::ffi::disk;

use super::values::{GetValues, same_name};

pub(super) fn refresh_disk_io<T: GetValues>(disks: &mut [T]) {
    let Some(drives) = disk::io_stats() else {
        return;
    };

    for drive in drives {
        if let Some(disk) = disks
            .iter_mut()
            .find(|disk| same_name(disk.dev_id(), &drive.name))
        {
            disk.update_old();
            *disk.get_read() = drive.rbytes;
            *disk.get_written() = drive.wbytes;
        }
    }
}

pub(super) fn get_dev_id(path: &[c_char]) -> Vec<c_char> {
    let mut start = None;
    let mut end = None;
    for (pos, c) in path.iter().enumerate().rev() {
        if *c == b'/' as c_char {
            start = Some(pos + 1);
            break;
        } else if end.is_none() && *c != 0 {
            end = Some(pos);
        }
    }
    let start = start.unwrap_or(0);
    match end {
        Some(end) => path[start..=end].to_vec(),
        None => path[start..].to_vec(),
    }
}
