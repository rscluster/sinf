mod inner;
mod list;
mod new;
#[cfg(all(test, target_os = "macos"))]
mod tests;

#[cfg(target_os = "macos")]
use std::ffi::CString;
use std::ffi::OsString;
use std::path::PathBuf;

use crate::sys::ffi::disk::VolumeUrl;
use crate::{Disk, DiskKind, DiskRefreshKind, DisksInner, Error};

use self::list::get_list;

pub(crate) struct DiskInner {
    pub(crate) type_: DiskKind,
    pub(crate) id: Option<u64>,
    pub(crate) name: OsString,
    #[cfg(target_os = "macos")]
    bsd_name: Option<CString>,
    pub(crate) file_system: OsString,
    pub(crate) mount_point: PathBuf,
    volume_url: VolumeUrl,
    pub(crate) total_space: u64,
    pub(crate) available_space: u64,
    pub(crate) is_removable: bool,
    pub(crate) is_read_only: bool,
    pub(crate) old_written_bytes: u64,
    pub(crate) old_read_bytes: u64,
    pub(crate) written_bytes: u64,
    pub(crate) read_bytes: u64,
    updated: bool,
    uuid: OsString,
}

#[cfg(test)]
impl Default for DiskInner {
    fn default() -> DiskInner {
        Self {
            type_: DiskKind::HDD,
            name: OsString::new(),
            id: None,
            #[cfg(target_os = "macos")]
            bsd_name: None,
            file_system: OsString::new(),
            mount_point: PathBuf::new(),
            volume_url: VolumeUrl::for_test(),
            total_space: 0,
            available_space: 0,
            is_removable: false,
            is_read_only: false,
            old_written_bytes: 0,
            old_read_bytes: 0,
            written_bytes: 0,
            read_bytes: 0,
            updated: false,
            uuid: OsString::new(),
        }
    }
}

impl DisksInner {
    pub(crate) fn new() -> Result<Self, Error> {
        Ok(Self {
            disks: Vec::with_capacity(2),
        })
    }

    pub(crate) fn refresh_specifics(
        &mut self,
        remove_not_listed_disks: bool,
        refresh_kind: DiskRefreshKind,
    ) {
        // SAFETY: No Objective-C objects are kept around, because this code makes no direct
        // Objective-C calls.
        crate::sys::ffi::with_autorelease(|| {
            get_list(&mut self.disks, refresh_kind);
        });

        if remove_not_listed_disks {
            self.disks.retain_mut(|disk| {
                if !disk.inner.updated {
                    return false;
                }
                disk.inner.updated = false;
                true
            });
        } else {
            for c in self.disks.iter_mut() {
                c.inner.updated = false;
            }
        }
    }

    pub(crate) fn list(&self) -> &[Disk] {
        &self.disks
    }

    pub(crate) fn list_mut(&mut self) -> &mut [Disk] {
        &mut self.disks
    }
}
