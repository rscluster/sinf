use std::ffi::OsStr;
use std::path::Path;

use crate::sys::ffi::disk::VolumeProperties;
use crate::{DiskKind, DiskRefreshKind, DiskUsage};

use super::DiskInner;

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
        crate::sys::ffi::with_autorelease(|| {
            self.refresh_kind(refresh_kind);
            self.refresh_io(refresh_kind);

            if refresh_kind.storage() {
                let props = if cfg!(target_os = "macos") && refresh_kind.fast_storage() {
                    VolumeProperties::fetch_fast_capacities(&self.volume_url)
                } else {
                    VolumeProperties::fetch_capacities(&self.volume_url)
                };
                match props {
                    Some(disk_props) => {
                        let capacities = disk_props.capacities();
                        match capacities.total {
                            Some(total_space) => self.total_space = total_space,
                            None => {
                                sinf_debug!("Failed to get disk total space");
                            }
                        }
                        match capacities.available {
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
            }
        });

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
                    .and_then(|name| crate::sys::inner::disk::get_disk_type(name.as_c_str()))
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
                .and_then(|name| crate::sys::inner::disk::get_disk_io(name.as_c_str()))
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
