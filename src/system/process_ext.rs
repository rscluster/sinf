use std::path::PathBuf;

use super::Process;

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
}
