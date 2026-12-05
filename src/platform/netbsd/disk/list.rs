use std::ffi::OsString;
use std::os::unix::ffi::OsStringExt;
use std::os::unix::fs::MetadataExt;
use std::path::PathBuf;

use super::DiskInner;
use super::inner::refresh_disk;
use super::io::get_dev_id;
use super::io::refresh_disk_io;
use crate::sys::ffi::disk;
use crate::sys::utils::c_buf_to_utf8_str;
use crate::{Disk, DiskRefreshKind};

pub fn get_all_list(
    container: &mut Vec<Disk>,
    remove_not_listed_disks: bool,
    refresh_kind: DiskRefreshKind,
) {
    let Some(fs_infos) = disk::mount_infos() else {
        return;
    };

    for fs_info in fs_infos {
        // Ignored disk.
        if (fs_info.flags & libc::MNT_IGNORE as u64) != 0 {
            continue;
        }
        // Non-local disk.
        if (fs_info.flags & libc::MNT_LOCAL as u64) == 0 {
            continue;
        }
        if fs_info.from_name[0] == 0 || fs_info.on_name[0] == 0 {
            // Skip entries with missing information.
            continue;
        }

        let fs_type: Vec<u8> = {
            let len = fs_info
                .fs_type
                .iter()
                .position(|x| *x == 0)
                .unwrap_or(fs_info.fs_type.len());
            fs_info.fs_type[..len].iter().map(|c| *c as u8).collect()
        };
        match &fs_type[..] {
            b"autofs" | b"devfs" | b"linprocfs" | b"procfs" | b"fdesc" | b"tmpfs" | b"linsysfs"
            | b"kernfs" | b"ptyfs" => {
                sinf_debug!(
                    "Memory filesystem `{:?}`, ignoring it.",
                    c_buf_to_utf8_str(&fs_info.fs_type),
                );
                continue;
            }
            _ => {}
        }

        let mount_point = match c_buf_to_utf8_str(&fs_info.on_name) {
            Some(m) => m,
            None => {
                sinf_debug!("Cannot get disk mount point, ignoring it.");
                continue;
            }
        };

        if mount_point == "/boot/efi" {
            continue;
        }

        // Extract the device name from `f_mntfromname` (e.g. "/dev/ld0a").
        let name = match c_buf_to_utf8_str(&fs_info.from_name) {
            Some(device_name) => OsString::from(device_name),
            None => {
                sinf_debug!("Cannot get disk device name, ignoring it.");
                continue;
            }
        };

        if let Some(disk) = container.iter_mut().find(|d| {
            d.inner.name == name
                && d.inner
                    .file_system
                    .as_encoded_bytes()
                    .iter()
                    .zip(fs_type.iter())
                    .all(|(a, b)| a == b)
        }) {
            // I/O usage is updated for all disks at once at the end.
            refresh_disk(&mut disk.inner, refresh_kind.without_io_usage());
            disk.inner.updated = true;
        } else {
            // USB keys and CDs are removable.
            let is_removable = if refresh_kind.storage() {
                [b"USB", b"usb"].iter().any(|b| *b == &fs_type[..])
                    || fs_type.starts_with(b"/dev/cd")
            } else {
                false
            };

            let device_id = std::fs::metadata(mount_point)
                .ok()
                .map(|metadata| metadata.dev());

            let mut disk = DiskInner {
                name,
                c_mount_point: fs_info.on_name.clone(),
                device_id,
                dev_id: get_dev_id(&fs_info.from_name),
                mount_point: PathBuf::from(mount_point),
                total_space: 0,
                available_space: 0,
                file_system: OsString::from_vec(fs_type),
                is_removable,
                is_read_only: false,
                read_bytes: 0,
                old_read_bytes: 0,
                written_bytes: 0,
                old_written_bytes: 0,
                updated: true,
            };
            // I/O usage is updated for all disks at once at the end.
            refresh_disk(&mut disk, refresh_kind.without_io_usage());
            container.push(Disk { inner: disk });
        }
    }

    if remove_not_listed_disks {
        container.retain_mut(|disk| {
            if !disk.inner.updated {
                return false;
            }
            disk.inner.updated = false;
            true
        });
    } else {
        for c in container.iter_mut() {
            c.inner.updated = false;
        }
    }

    if refresh_kind.io_usage() {
        refresh_disk_io(container);
    }
}
