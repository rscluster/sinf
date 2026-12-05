use std::ffi::OsStr;
use std::path::Path;

use objc2_core_foundation::{
    kCFURLVolumeAvailableCapacityForImportantUsageKey, kCFURLVolumeAvailableCapacityKey,
    kCFURLVolumeTotalCapacityKey,
};

use crate::sys::ffi::disk::{build_requested_properties, get_disk_properties, get_int_value};
use crate::{DiskKind, DiskRefreshKind, DiskUsage};

use super::DiskInner;
use super::properties::get_available_volume_space;

impl DiskInner {
    pub(crate) fn kind(&self) -> DiskKind {
        self.type_
    }

    pub(crate) fn id(&self) -> Option<u64> {
        self.id
    }

    pub(crate) fn name(&self) -> &OsStr {
        &self.name
    }

    pub(crate) fn file_system(&self) -> &OsStr {
        &self.file_system
    }

    pub(crate) fn mount_point(&self) -> &Path {
        &self.mount_point
    }

    pub(crate) fn total_space(&self) -> u64 {
        self.total_space
    }

    pub(crate) fn available_space(&self) -> u64 {
        self.available_space
    }

    pub(crate) fn is_removable(&self) -> bool {
        self.is_removable
    }

    pub(crate) fn is_read_only(&self) -> bool {
        self.is_read_only
    }

    pub(crate) fn refresh_specifics(&mut self, refresh_kind: DiskRefreshKind) -> bool {
        self.refresh_kind(refresh_kind);
        self.refresh_io(refresh_kind);

        if refresh_kind.storage() {
            if let Some(requested_properties) = build_requested_properties(&[
                kCFURLVolumeTotalCapacityKey,
                kCFURLVolumeAvailableCapacityKey,
                kCFURLVolumeAvailableCapacityForImportantUsageKey,
            ]) {
                match get_disk_properties(self.url(), &requested_properties) {
                    Some(disk_props) => {
                        match get_int_value(&disk_props, kCFURLVolumeTotalCapacityKey) {
                            Some(total_space) => self.total_space = total_space,
                            None => {
                                sinf_debug!("Failed to get disk total space");
                            }
                        }
                        match get_available_volume_space(&disk_props) {
                            Some(available_space) => self.available_space = available_space,
                            None => {
                                sinf_debug!("Failed to get disk available space");
                            }
                        }
                    }
                    None => {
                        sinf_debug!("Failed to get disk properties");
                    }
                }
            } else {
                sinf_debug!("failed to create volume key list, skipping refresh");
            }
        }

        true
    }

    pub(crate) fn usage(&self) -> DiskUsage {
        DiskUsage {
            read_bytes: self.read_bytes.saturating_sub(self.old_read_bytes),
            total_read_bytes: self.read_bytes,
            written_bytes: self.written_bytes.saturating_sub(self.old_written_bytes),
            total_written_bytes: self.written_bytes,
        }
    }

    pub(super) fn refresh_kind(&mut self, refresh_kind: DiskRefreshKind) {
        if refresh_kind.kind() && self.type_ == DiskKind::Unknown(-1) {
            // Note: `vfs_fsadd` is used to register filesystem types by macOS kernel extensions: https://github.com/search?q=org%3Aapple-oss-distributions+vfs_fsadd&type=code
            if self.file_system == "smbfs" || self.file_system == "nfs" {
                self.type_ = DiskKind::Network;
                return;
            }

            #[cfg(target_os = "macos")]
            {
                match self
                    .bsd_name
                    .as_ref()
                    .and_then(|name| crate::sys::inner::disk::get_disk_type(name))
                {
                    Some(type_) => self.type_ = type_,
                    None => {
                        sinf_debug!("Failed to retrieve `DiskKind`");
                    }
                }
            }
            #[cfg(not(target_os = "macos"))]
            {
                self.type_ = DiskKind::SSD;
            }
        }
    }

    #[cfg(target_os = "macos")]
    pub(super) fn refresh_io(&mut self, refresh_kind: DiskRefreshKind) {
        if refresh_kind.io_usage() {
            match self
                .bsd_name
                .as_ref()
                .and_then(|name| crate::sys::inner::disk::get_disk_io(name))
            {
                Some((read_bytes, written_bytes)) => {
                    self.old_read_bytes = self.read_bytes;
                    self.old_written_bytes = self.written_bytes;
                    self.read_bytes = read_bytes;
                    self.written_bytes = written_bytes;
                }
                None => {
                    sinf_debug!("Failed to update disk i/o stats");
                }
            }
        }
    }

    #[cfg(not(target_os = "macos"))]
    pub(super) fn refresh_io(&mut self, _refresh_kind: DiskRefreshKind) {}
}
