use super::{MemoryPressure, Process, System};

/// Detailed information about a cgroup hierarchy.
///
/// On Linux and Android the cgroup v2 hierarchy is fully supported. When both
/// v2 and v1 memberships are present, v2 is preferred. Cgroup v1 support is
/// best effort: the memory controller is always attempted and CPU and PID
/// controllers are filled when their mounts can be resolved. Fields that are
/// not available are `None` or empty; values are never synthesized.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, PartialEq)]
pub struct CGroupDetails {
    /// Cgroup hierarchy version (`1` or `2`).
    pub version: u8,
    /// Cgroup path with a leading `/`.
    pub path: String,
    /// Controllers listed for the cgroup, when available.
    pub controllers: Vec<String>,
    /// Memory controller details.
    pub memory: Option<CGroupMemory>,
    /// CPU controller details.
    pub cpu: Option<CGroupCpu>,
    /// PID controller details.
    pub pids: Option<CGroupPids>,
    /// I/O controller details.
    pub io: Option<CGroupIo>,
    /// Pressure stall information for CPU, memory and I/O.
    pub pressure: MemoryPressure,
}

/// Memory controller details of a cgroup.
///
/// For cgroup v2 these come from `memory.max`, `memory.current`,
/// `memory.swap.max`, `memory.swap.current` and `memory.stat`. For cgroup v1
/// they come from `memory.limit_in_bytes`, `memory.usage_in_bytes`,
/// `memory.memsw.*` and `memory.stat`. Unlimited limits are represented as
/// `None`.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CGroupMemory {
    /// Memory limit in bytes, or `None` when unlimited or unavailable.
    pub limit_bytes: Option<u64>,
    /// Current memory usage in bytes.
    pub usage_bytes: Option<u64>,
    /// Swap limit in bytes, or `None` when unlimited or unavailable.
    pub swap_limit_bytes: Option<u64>,
    /// Current swap usage in bytes.
    pub swap_usage_bytes: Option<u64>,
    /// Resident/anon memory in bytes.
    pub rss_bytes: Option<u64>,
}

/// CPU controller details of a cgroup.
///
/// For cgroup v2 these come from `cpu.weight`, `cpu.max` and `cpu.stat`. For
/// cgroup v1 they come from `cpu.shares`, `cpu.cfs_quota_us`,
/// `cpu.cfs_period_us` and `cpuacct.usage` (converted from nanoseconds to
/// microseconds). Values that are unavailable or unlimited are represented as
/// `None`.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CGroupCpu {
    /// Relative CPU weight or shares.
    pub weight: Option<u64>,
    /// Maximum CPU quota in microseconds, or `None` when unlimited.
    pub max_quota_micros: Option<u64>,
    /// CPU period in microseconds.
    pub period_micros: Option<u64>,
    /// Total CPU usage in microseconds.
    pub usage_micros: Option<u64>,
}

/// PID controller details of a cgroup.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CGroupPids {
    /// Current number of processes in the cgroup.
    pub current: Option<u64>,
    /// Maximum number of processes, or `None` when unlimited or unavailable.
    pub max: Option<u64>,
}

/// I/O controller details of a cgroup.
///
/// Cgroup v2 values are summed from all lines of `io.stat`. Cgroup v1 I/O
/// accounting is not parsed and stays `None`.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CGroupIo {
    /// Bytes read, summed over all devices.
    pub read_bytes: Option<u64>,
    /// Bytes written, summed over all devices.
    pub write_bytes: Option<u64>,
    /// Read I/O operations, summed over all devices.
    pub read_iops: Option<u64>,
    /// Write I/O operations, summed over all devices.
    pub write_iops: Option<u64>,
}

impl System {
    /// Returns detailed cgroup information for the current process.
    ///
    /// On Linux and Android this reads `/proc/self/cgroup` and delegates to
    /// the cgroup backend. Cgroup v2 is fully supported; cgroup v1 is best
    /// effort. Other platforms return `None`.
    pub fn cgroup_details(&self) -> Option<CGroupDetails> {
        cfg_select! {
            any(target_os = "linux", target_os = "android") => {
                crate::sys::cgroup::details_for_system()
            }
            _ => None,
        }
    }
}

impl Process {
    /// Returns detailed cgroup information for the process.
    ///
    /// On Linux and Android this reads `/proc/<pid>/cgroup` and delegates to
    /// the cgroup backend. Cgroup v2 is fully supported; cgroup v1 is best
    /// effort. Other platforms return `None`.
    pub fn cgroup(&self) -> Option<CGroupDetails> {
        cfg_select! {
            any(target_os = "linux", target_os = "android") => self.inner.cgroup(),
            _ => None,
        }
    }
}
