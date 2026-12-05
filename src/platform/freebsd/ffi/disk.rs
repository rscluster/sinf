#![allow(non_camel_case_types, dead_code)]

use std::marker::PhantomData;
use std::ptr::NonNull;

use libc::{c_char, c_int, c_void, devstat};

// Definitions come from: https://github.com/freebsd/freebsd-src/blob/main/lib/libdevstat/devstat.h

pub(crate) const DEVSTAT_READ: usize = 0x01;
pub(crate) const DEVSTAT_WRITE: usize = 0x02;

#[link(name = "geom")]
unsafe extern "C" {
    fn geom_stats_open() -> c_int;
    fn geom_stats_snapshot_get() -> *mut c_void;
    fn geom_stats_snapshot_next(arg: *mut c_void) -> *mut devstat;
    fn geom_stats_snapshot_reset(arg: *mut c_void);
    fn geom_stats_snapshot_free(arg: *mut c_void);
}

// Most of this code is adapted from `gstat-rs` (https://github.com/asomers/gstat-rs).
pub(crate) struct GeomSnapshot(NonNull<c_void>);

impl GeomSnapshot {
    pub(crate) fn new() -> Option<Self> {
        match NonNull::new(unsafe { geom_stats_snapshot_get() }) {
            Some(n) => Some(Self(n)),
            None => {
                sinf_debug!("geom_stats_snapshot_get failed");
                None
            }
        }
    }

    pub(crate) fn iter(&mut self) -> GeomSnapshotIter<'_> {
        GeomSnapshotIter(self)
    }

    fn reset(&mut self) {
        unsafe { geom_stats_snapshot_reset(self.0.as_mut()) }
    }
}

impl Drop for GeomSnapshot {
    fn drop(&mut self) {
        unsafe { geom_stats_snapshot_free(self.0.as_mut()) };
    }
}

pub(crate) struct Devstat<'a> {
    devstat: NonNull<devstat>,
    phantom: PhantomData<&'a devstat>,
}

impl Devstat<'_> {
    pub(crate) fn device_name(&self) -> &[c_char] {
        // Safety: the devstat entry is valid for the lifetime of the snapshot iterator.
        unsafe { &self.devstat.as_ref().device_name }
    }

    pub(crate) fn unit_number(&self) -> i32 {
        // Safety: the devstat entry is valid for the lifetime of the snapshot iterator.
        unsafe { self.devstat.as_ref().unit_number }
    }

    pub(crate) fn bytes(&self, kind: usize) -> u64 {
        // Safety: the devstat entry is valid for the lifetime of the snapshot iterator.
        unsafe { self.devstat.as_ref().bytes[kind] }
    }
}

pub(crate) struct GeomSnapshotIter<'a>(&'a mut GeomSnapshot);

impl<'a> Iterator for GeomSnapshotIter<'a> {
    type Item = Devstat<'a>;

    fn next(&mut self) -> Option<Self::Item> {
        let raw = unsafe { geom_stats_snapshot_next(self.0.0.as_mut()) };
        NonNull::new(raw).map(|devstat| Devstat {
            devstat,
            phantom: PhantomData,
        })
    }
}

impl Drop for GeomSnapshotIter<'_> {
    fn drop(&mut self) {
        self.0.reset();
    }
}

pub(crate) fn initialize_geom() -> Result<(), ()> {
    let version = unsafe { libc::devstat_getversion(std::ptr::null_mut()) };
    if version != 6 {
        // Only devstat version 6 is handled for now.
        sinf_debug!("version {version} of devstat is not supported");
        return Err(());
    }
    let r = unsafe { geom_stats_open() };
    if r != 0 {
        sinf_debug!("`geom_stats_open` failed: {r}");
        Err(())
    } else {
        Ok(())
    }
}

pub(crate) struct MountInfo {
    pub(crate) from_name: Vec<c_char>,
    pub(crate) on_name: Vec<c_char>,
    pub(crate) fs_type: Vec<c_char>,
}

pub(crate) fn mount_infos() -> Option<Vec<MountInfo>> {
    let mut fs_infos: *mut libc::statfs = std::ptr::null_mut();
    let count = unsafe { libc::getmntinfo(&mut fs_infos, libc::MNT_WAIT) };
    if count < 1 {
        return None;
    }

    // Safety: `getmntinfo` returned a valid array of `count` entries.
    let fs_infos = unsafe { std::slice::from_raw_parts(fs_infos, count as usize) };
    Some(
        fs_infos
            .iter()
            .map(|fs_info| MountInfo {
                from_name: fs_info.f_mntfromname.to_vec(),
                on_name: fs_info.f_mntonname.to_vec(),
                fs_type: fs_info.f_fstypename.to_vec(),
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
