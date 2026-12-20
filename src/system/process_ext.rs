use std::path::PathBuf;

use super::Process;
use crate::Gid;

/// Process I/O counters.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ProcessIo {
    /// Bytes read from storage.
    pub read_bytes: u64,
    /// Bytes written to storage.
    pub write_bytes: u64,
    /// Bytes written but cancelled before reaching storage.
    pub canceled_write_bytes: u64,
    /// Bytes read through read-like syscalls.
    pub rchar: u64,
    /// Bytes written through write-like syscalls.
    pub wchar: u64,
    /// Read syscalls.
    pub syscr: u64,
    /// Write syscalls.
    pub syscw: u64,
}

/// A process namespace.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProcessNamespace {
    /// Namespace kind, for example `pid`, `net` or `mnt`.
    pub kind: String,
    /// Namespace inode.
    pub inode: u64,
}

/// Per-process TCP traffic.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ProcessNetwork {
    /// Bytes received through TCP sockets.
    pub received_bytes: u64,
    /// Bytes acknowledged by TCP sockets.
    pub transmitted_bytes: u64,
    /// Number of matched TCP sockets.
    pub tcp_sockets: usize,
}

/// A resource limit pair from `/proc/<pid>/limits`.
///
/// `None` means the limit is unlimited (`unlimited` in `/proc/<pid>/limits`)
/// or that the value could not be parsed.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProcessLimit {
    /// Soft limit.
    pub soft: Option<u64>,
    /// Hard limit.
    pub hard: Option<u64>,
}

/// Resource limits for a process, parsed from `/proc/<pid>/limits`.
///
/// A field is `None` if the corresponding line is not present or could not
/// be parsed. When present, an `unlimited` soft or hard value is represented
/// as `None` inside [`ProcessLimit`].
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ProcessLimits {
    /// Maximum CPU time, in seconds.
    pub max_cpu_time: Option<ProcessLimit>,
    /// Maximum file size, in bytes.
    pub max_file_size: Option<ProcessLimit>,
    /// Maximum data size, in bytes.
    pub max_data_size: Option<ProcessLimit>,
    /// Maximum stack size, in bytes.
    pub max_stack_size: Option<ProcessLimit>,
    /// Maximum core file size, in bytes.
    pub max_core_file_size: Option<ProcessLimit>,
    /// Maximum resident set size, in bytes.
    pub max_resident_set: Option<ProcessLimit>,
    /// Maximum number of processes.
    pub max_processes: Option<ProcessLimit>,
    /// Maximum number of open files.
    pub max_open_files: Option<ProcessLimit>,
    /// Maximum locked memory, in bytes.
    pub max_locked_memory: Option<ProcessLimit>,
    /// Maximum address space, in bytes.
    pub max_address_space: Option<ProcessLimit>,
    /// Maximum number of file locks.
    pub max_file_locks: Option<ProcessLimit>,
    /// Maximum number of pending signals.
    pub max_pending_signals: Option<ProcessLimit>,
    /// Maximum POSIX message queue size, in bytes.
    pub max_msgqueue_size: Option<ProcessLimit>,
    /// Maximum nice priority.
    pub max_nice_priority: Option<ProcessLimit>,
    /// Maximum real-time priority.
    pub max_realtime_priority: Option<ProcessLimit>,
    /// Maximum real-time timeout, in microseconds.
    pub max_realtime_timeout: Option<ProcessLimit>,
}

/// Linux capability sets of a process, parsed from `/proc/<pid>/status`.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProcessCapabilities {
    /// Inheritable capability bitmask.
    pub inheritable: u64,
    /// Permitted capability bitmask.
    pub permitted: u64,
    /// Effective capability bitmask.
    pub effective: u64,
    /// Bounding capability bitmask.
    pub bounding: u64,
    /// Ambient capability bitmask, when exposed by the kernel.
    pub ambient: Option<u64>,
}

impl Process {
    /// Returns the list of open files and file descriptors.
    ///
    /// Available on Linux, Android and Windows. Windows enumerates the
    /// process's file handles and resolves their paths.
    pub fn open_files_list(&self) -> Option<Vec<PathBuf>> {
        cfg_select! {
            any(target_os = "linux", target_os = "android", windows) => {
                self.inner.open_files_list()
            }
            _ => None,
        }
    }

    /// Returns the scheduling priority.
    ///
    /// Available on Linux, Android and Windows. On Windows this is the raw
    /// `GetPriorityClass` value.
    pub fn priority(&self) -> Option<i32> {
        cfg_select! {
            any(target_os = "linux", target_os = "android", windows) => self.inner.priority(),
            _ => None,
        }
    }

    /// Returns the nice value.
    ///
    /// Available on Linux, Android and Windows. Windows has no native nice
    /// value; it is approximated from the process priority class.
    pub fn nice(&self) -> Option<i32> {
        cfg_select! {
            any(target_os = "linux", target_os = "android", windows) => self.inner.nice(),
            _ => None,
        }
    }

    /// Returns the CPUs the process is allowed to run on.
    ///
    /// Available on Linux, Android and Windows. On Windows the mask covers the
    /// current processor group.
    pub fn affinity(&self) -> Option<Vec<usize>> {
        cfg_select! {
            any(target_os = "linux", target_os = "android", windows) => self.inner.affinity(),
            _ => None,
        }
    }

    /// Returns the process I/O counters.
    ///
    /// Available on Linux, Android and Windows. Windows exposes the byte
    /// counters from `GetProcessIoCounters`; syscall counters are zero.
    pub fn io(&self) -> Option<ProcessIo> {
        cfg_select! {
            any(target_os = "linux", target_os = "android", windows) => self.inner.io(),
            _ => None,
        }
    }

    /// Returns the namespaces of the process.
    ///
    /// This is only available on Linux and Android. Windows has no equivalent
    /// and returns `None`.
    pub fn namespaces(&self) -> Option<Vec<ProcessNamespace>> {
        cfg_select! {
            any(target_os = "linux", target_os = "android", windows) => self.inner.namespaces(),
            _ => None,
        }
    }

    /// Returns the security context of the process, for example an AppArmor or SELinux label.
    ///
    /// Available on Linux, Android and Windows. Windows reports the token
    /// integrity level (`Low`, `Medium`, `High`, `System`, ...).
    pub fn security_context(&self) -> Option<String> {
        cfg_select! {
            any(target_os = "linux", target_os = "android", windows) => {
                self.inner.security_context()
            }
            _ => None,
        }
    }

    /// Returns the inodes of the sockets opened by the process.
    ///
    /// This is only available on Linux and Android. Inodes can be matched with
    /// `Networks::connections`. Windows has no socket inodes and returns `None`.
    pub fn socket_inodes(&self) -> Option<Vec<u64>> {
        cfg_select! {
            any(target_os = "linux", target_os = "android", windows) => self.inner.socket_inodes(),
            _ => None,
        }
    }

    /// Returns TCP traffic accounted to this process.
    ///
    /// Available on Linux, Android and Windows. Linux/Android counters come
    /// from `TCP_INFO`; Windows uses TCP extended statistics. On Windows,
    /// enabling byte collection normally requires administrator privileges;
    /// `tcp_sockets` is still populated when that fails.
    pub fn network_usage(&self) -> Option<ProcessNetwork> {
        cfg_select! {
            any(target_os = "linux", target_os = "android", windows) => self.inner.network_usage(),
            _ => None,
        }
    }

    /// Returns the resource limits of the process.
    ///
    /// This is only available on Linux and Android, where it is parsed from
    /// `/proc/<pid>/limits`. Other platforms return `None`.
    pub fn limits(&self) -> Option<ProcessLimits> {
        cfg_select! {
            any(target_os = "linux", target_os = "android") => self.inner.limits(),
            _ => None,
        }
    }

    /// Returns the Linux capability sets of the process.
    ///
    /// This is only available on Linux and Android, where it is parsed from
    /// `/proc/<pid>/status`. Other platforms return `None`.
    pub fn capabilities(&self) -> Option<ProcessCapabilities> {
        cfg_select! {
            any(target_os = "linux", target_os = "android") => self.inner.capabilities(),
            _ => None,
        }
    }

    /// Returns the seccomp mode of the process, parsed from `/proc/<pid>/status`.
    ///
    /// Values follow the kernel documentation: `0` means disabled, `1` means
    /// strict mode and `2` means filter mode. Only available on Linux and
    /// Android; other platforms return `None`.
    pub fn seccomp_mode(&self) -> Option<u32> {
        cfg_select! {
            any(target_os = "linux", target_os = "android") => self.inner.seccomp_mode(),
            _ => None,
        }
    }

    /// Returns whether `no_new_privs` is set for the process.
    ///
    /// Parsed from `NoNewPrivs` in `/proc/<pid>/status`. Only available on
    /// Linux and Android; other platforms return `None`.
    pub fn no_new_privs(&self) -> Option<bool> {
        cfg_select! {
            any(target_os = "linux", target_os = "android") => self.inner.no_new_privs(),
            _ => None,
        }
    }

    /// Returns the OOM killer score of the process from `/proc/<pid>/oom_score`.
    ///
    /// Only available on Linux and Android; other platforms return `None`.
    pub fn oom_score(&self) -> Option<i32> {
        cfg_select! {
            any(target_os = "linux", target_os = "android") => self.inner.oom_score(),
            _ => None,
        }
    }

    /// Returns the OOM killer score adjustment from `/proc/<pid>/oom_score_adj`.
    ///
    /// Only available on Linux and Android; other platforms return `None`.
    pub fn oom_score_adj(&self) -> Option<i32> {
        cfg_select! {
            any(target_os = "linux", target_os = "android") => self.inner.oom_score_adj(),
            _ => None,
        }
    }

    /// Returns the supplementary group IDs of the process.
    ///
    /// On Linux and Android this is parsed from `Groups` in
    /// `/proc/<pid>/status`. On Windows it returns the SIDs of the groups in
    /// the process token (excluding deny-only groups). Other platforms return
    /// `None`.
    pub fn supplementary_groups(&self) -> Option<Vec<Gid>> {
        cfg_select! {
            any(target_os = "linux", target_os = "android", windows) => {
                self.inner.supplementary_groups()
            }
            _ => None,
        }
    }

    /// Returns the number of threads in the process.
    ///
    /// Parsed from `Threads` in `/proc/<pid>/status` on Linux and Android.
    /// On Windows it comes from the Toolhelp process snapshot's thread count.
    /// On macOS it comes from `proc_taskinfo.pti_threadnum`. Other platforms
    /// return `None`.
    pub fn thread_count(&self) -> Option<u32> {
        cfg_select! {
            any(
                target_os = "linux",
                target_os = "android",
                target_os = "macos",
                target_os = "ios",
                windows
            ) => {
                self.inner.thread_count()
            }
            _ => None,
        }
    }

    /// Returns the preferred cgroup path of the process.
    ///
    /// On Linux and Android this reads `/proc/<pid>/cgroup`, prefers the
    /// unified v2 (`0::`) entry when present, otherwise falls back to the v1
    /// memory controller entry, and normalizes the result with a leading `/`.
    /// Other platforms return `None`.
    pub fn cgroup_path(&self) -> Option<String> {
        cfg_select! {
            any(target_os = "linux", target_os = "android") => self.inner.cgroup_path(),
            _ => None,
        }
    }
}
