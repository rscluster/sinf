use std::ffi::OsStr;
use std::path::Path;

use crate::sys::ffi::disk::{DiskDeviceKind, get_disk_kind, get_drive_size, open_volume};
use crate::sys::ffi::disk_details;
use crate::{DiskKind, DiskRefreshKind, DiskUsage};

use super::DiskInner;

impl DiskInner {
    pub(crate) fn kind(&self) -> DiskKind {
        self.type_
    }

    pub(crate) fn name(&self) -> &OsStr {
        &self.name
    }

    pub(crate) fn id(&self) -> Option<u64> {
        self.volume_serial_number.map(|v| v as u64)
    }

    pub(crate) fn file_system(&self) -> &OsStr {
        &self.file_system
    }

    pub(crate) fn mount_point(&self) -> &Path {
        self.s_mount_point.as_ref()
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

    pub(crate) fn refresh_specifics(&mut self, refreshes: DiskRefreshKind) -> bool {
        if self.type_ != DiskKind::Network
            && (refreshes.kind() || refreshes.io_usage())
            && let Some(handle) = open_volume(&self.device_path)
        {
            if self.disk_number.is_none()
                && let Some(number) = disk_details::storage_device_number(&handle)
            {
                self.disk_number = Some(number.device_number);
                self.partition_number = Some(number.partition_number);
            }
            if refreshes.kind() && self.type_ == DiskKind::Unknown(-1) {
                self.type_ = match get_disk_kind(&handle) {
                    DiskDeviceKind::DiskImage => DiskKind::DiskImage,
                    DiskDeviceKind::External => DiskKind::External,
                    DiskDeviceKind::Hdd => DiskKind::HDD,
                    DiskDeviceKind::Ssd => DiskKind::SSD,
                    DiskDeviceKind::Unknown => DiskKind::Unknown(-1),
                };
            }

            if refreshes.io_usage() {
                if let Some(io) = disk_details::disk_io(&handle) {
                    self.old_read_bytes = self.read_bytes;
                    self.old_written_bytes = self.written_bytes;
                    self.read_bytes = io.read_bytes;
                    self.written_bytes = io.write_bytes;
                    self.io = io;
                } else {
                    sinf_debug!("Failed to update disk i/o stats");
                }
            }
        }

        if refreshes.storage()
            && let Some((total_space, available_space)) = get_drive_size(&self.mount_point)
        {
            self.total_space = total_space;
            self.available_space = available_space;
        }
        true
    }

    pub(crate) fn io(&self) -> crate::DiskIo {
        self.io
    }

    pub(crate) fn usage(&self) -> DiskUsage {
        DiskUsage {
            read_bytes: self.read_bytes.saturating_sub(self.old_read_bytes),
            total_read_bytes: self.read_bytes,
            written_bytes: self.written_bytes.saturating_sub(self.old_written_bytes),
            total_written_bytes: self.written_bytes,
        }
    }
}
