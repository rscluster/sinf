use super::{Disk, DiskHealth, DiskIo, InodeUsage, Partition};

impl Disk {
    /// Returns the partitions of the physical device backing this mount.
    ///
    /// Available on Linux, Android and Windows.
    pub fn partitions(&self) -> Vec<Partition> {
        cfg_select! {
            any(target_os = "linux", target_os = "android", windows) => {
                crate::sys::disk::partitions_for(&self.inner)
            }
            _ => Vec::new(),
        }
    }

    /// Returns the health and identity information of the backing device.
    ///
    /// Available on Linux, Android and Windows. Values that the kernel or the
    /// device driver do not expose are `None`.
    pub fn health(&self) -> Option<DiskHealth> {
        cfg_select! {
            any(target_os = "linux", target_os = "android", windows) => {
                crate::sys::disk::health(&self.inner)
            }
            _ => None,
        }
    }

    /// Returns the inode usage of the mounted file system.
    ///
    /// This is only available on Linux and Android.
    pub fn inodes(&self) -> Option<InodeUsage> {
        cfg_select! {
            any(target_os = "linux", target_os = "android") => {
                crate::sys::disk::inodes(self.inner.mount_point())
            }
            _ => None,
        }
    }

    /// Returns the mount options of the mounted file system.
    ///
    /// Available on Linux, Android and Windows. Windows reports the volume
    /// capability flags exposed by `GetVolumeInformationW`.
    pub fn mount_options(&self) -> Vec<String> {
        cfg_select! {
            any(target_os = "linux", target_os = "android") => {
                crate::sys::disk::mount_options(self.inner.mount_point())
            }
            windows => crate::sys::disk::mount_options(&self.inner),
            _ => Vec::new(),
        }
    }

    /// Returns the I/O counters of the backing block device.
    ///
    /// Available on Linux, Android and Windows.
    pub fn io(&self) -> Option<DiskIo> {
        cfg_select! {
            any(target_os = "linux", target_os = "android", windows) => {
                Some(self.inner.io())
            }
            _ => None,
        }
    }
}
