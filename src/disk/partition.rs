use std::path::PathBuf;

/// A disk partition.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Partition {
    /// Kernel device name, for example `nvme0n1p1`.
    pub name: String,
    /// Device path, for example `/dev/nvme0n1p1`.
    pub device: PathBuf,
    /// Parent device name.
    pub parent: Option<String>,
    /// Partition number.
    pub number: Option<u32>,
    /// First sector.
    pub start_sector: Option<u64>,
    /// Size in bytes.
    pub size_bytes: u64,
    /// Whether the partition is read-only.
    pub read_only: bool,
    /// Mount point, when mounted.
    pub mount_point: Option<PathBuf>,
    /// File system type, when mounted.
    pub file_system: Option<String>,
    /// Mount options, when mounted.
    pub mount_options: Vec<String>,
}

/// Inode usage of a mounted file system.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct InodeUsage {
    /// Total inodes.
    pub total: u64,
    /// Free inodes.
    pub free: u64,
    /// Used inodes.
    pub used: u64,
}

/// Disk I/O counters.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct DiskIo {
    /// Bytes read.
    pub read_bytes: u64,
    /// Bytes written.
    pub write_bytes: u64,
    /// Completed read operations.
    pub read_operations: u64,
    /// Completed write operations.
    pub write_operations: u64,
    /// Milliseconds spent doing I/O.
    pub io_time_ms: u64,
    /// Weighted milliseconds spent doing I/O.
    pub weighted_io_time_ms: u64,
}

/// Disk health and identity information.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Default, PartialEq)]
pub struct DiskHealth {
    /// Whether the device reports a healthy state.
    pub healthy: Option<bool>,
    /// Temperature in Celsius.
    pub temperature_celsius: Option<f32>,
    /// SSD wear level percentage.
    pub wear_level_percent: Option<f32>,
    /// Power-on hours.
    pub power_on_hours: Option<u64>,
    /// Reallocated sectors.
    pub reallocated_sectors: Option<u64>,
    /// Pending sectors.
    pub pending_sectors: Option<u64>,
    /// Reported media errors.
    pub media_errors: Option<u64>,
    /// Device model.
    pub model: Option<String>,
    /// Device serial number.
    pub serial: Option<String>,
    /// Firmware revision.
    pub firmware: Option<String>,
}
