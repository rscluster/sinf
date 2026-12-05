#![allow(dead_code, non_camel_case_types)]

use std::ffi::c_char;
use std::ptr::null_mut;

use super::system::{CTL_HW, HW_IOSTATS, get_sysctl_raw};

pub(crate) const IOSTATNAMELEN: usize = 16;

#[repr(C)]
pub(crate) struct io_sysctl {
    pub(crate) name: [c_char; IOSTATNAMELEN],
    pub(crate) busy: i32,
    pub(crate) type_: i32,
    pub(crate) xfer: u64,
    pub(crate) seek: u64,
    pub(crate) bytes: u64,
    pub(crate) attachtime_sec: u32,
    pub(crate) attachtime_usec: u32,
    pub(crate) timestamp_sec: u32,
    pub(crate) timestamp_usec: u32,
    pub(crate) time_sec: u32,
    pub(crate) time_usec: u32,
    pub(crate) rxfer: u64,
    pub(crate) rbytes: u64,
    pub(crate) wxfer: u64,
    pub(crate) wbytes: u64,
    pub(crate) wait_sec: u32,
    pub(crate) wait_usec: u32,
    pub(crate) waitsum_sec: u32,
    pub(crate) waitsum_usec: u32,
    pub(crate) busysum_sec: u32,
    pub(crate) busysum_usec: u32,
}

pub(crate) fn io_stats() -> Option<Vec<io_sysctl>> {
    const IO_SYSCTL_SIZE: usize = std::mem::size_of::<io_sysctl>();
    let mib = &[CTL_HW, HW_IOSTATS, IO_SYSCTL_SIZE as libc::c_int];
    let mut size: libc::size_t = 0;

    if !get_sysctl_raw(mib, null_mut(), &mut size) {
        sinf_debug!("failed to get iostats info");
        return None;
    }
    let nb_drives = size as usize / IO_SYSCTL_SIZE;
    if nb_drives < 1 {
        sinf_debug!("no drive");
        return None;
    }
    let mut drives: Vec<io_sysctl> = Vec::with_capacity(nb_drives);
    if !get_sysctl_raw(mib, drives.as_mut_ptr() as *mut _, &mut size) {
        sinf_debug!("failed to get iostats drives");
        return None;
    }
    let nb_drives = (size as usize / IO_SYSCTL_SIZE).min(drives.capacity());
    // Safety: the successful `sysctl` call initialized `nb_drives` entries.
    unsafe {
        drives.set_len(nb_drives);
    }
    Some(drives)
}

pub(crate) struct MountInfo {
    pub(crate) from_name: Vec<c_char>,
    pub(crate) on_name: Vec<c_char>,
    pub(crate) fs_type: Vec<c_char>,
    pub(crate) flags: u64,
}

pub(crate) fn mount_infos() -> Option<Vec<MountInfo>> {
    let mut mnt_buf: *mut libc::statvfs = null_mut();
    let count = unsafe { libc::getmntinfo(&mut mnt_buf, libc::MNT_WAIT) };
    if count < 1 {
        return None;
    }

    // Safety: `getmntinfo` returned a valid array of `count` entries.
    let mnt_buf = unsafe { std::slice::from_raw_parts(mnt_buf, count as usize) };
    Some(
        mnt_buf
            .iter()
            .map(|fs_info| MountInfo {
                from_name: fs_info.f_mntfromname.to_vec(),
                on_name: fs_info.f_mntonname.to_vec(),
                fs_type: fs_info.f_fstypename.to_vec(),
                flags: fs_info.f_flag as u64,
            })
            .collect(),
    )
}

pub(crate) struct StatVfs {
    pub(crate) total_space: u64,
    pub(crate) available_space: u64,
    pub(crate) is_read_only: bool,
}

pub(crate) fn statvfs(c_mount_point: &[c_char]) -> Option<StatVfs> {
    let mut vfs: libc::statvfs = unsafe { std::mem::zeroed() };
    if unsafe { libc::statvfs(c_mount_point.as_ptr(), &mut vfs) < 0 } {
        sinf_debug!("statvfs failed");
        return None;
    }

    let block_size = vfs.f_frsize as u64;
    Some(StatVfs {
        total_space: vfs.f_blocks.saturating_mul(block_size),
        available_space: vfs.f_favail.saturating_mul(block_size),
        is_read_only: (vfs.f_flag & libc::ST_RDONLY) != 0,
    })
}
