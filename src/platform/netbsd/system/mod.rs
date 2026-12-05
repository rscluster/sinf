use crate::{
    Cpu, CpuRefreshKind, Error, LoadAvg, MemoryRefreshKind, Pid, Process, ProcessRefreshKind,
    ProcessesToUpdate,
};

use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, SystemTime};

use crate::platform::bsd::ffi::system::init_mib;
use crate::sys::cpu::CpusWrapper;
use crate::sys::ffi::process::Kvm;
use crate::sys::ffi::system::{block_size, get_sys_value, get_sys_value_by_name, page_size};

use super::ffi;

use libc::c_int;

#[doc = "This is the minimum interval time used internally by `sinf` to refresh the CPU time. This value differs from one OS to another."]
pub const MINIMUM_CPU_UPDATE_INTERVAL: Duration = Duration::from_millis(250);

pub(crate) struct SystemInner {
    process_list: HashMap<Pid, Process>,
    mem_total: u64,
    mem_free: u64,
    mem_used: u64,
    mem_available: u64,
    swap_total: u64,
    swap_used: u64,
    system_info: SystemInfo,
    cpus: CpusWrapper,
}

/// Provides convenient access to system information.
pub(crate) struct SystemInfo {
    pub(crate) page_size: u64,
    pub(crate) kd: Option<Kvm>,
    /// From the NetBSD manual: "The kernel fixed-point scale factor".
    pub(crate) fscale: f32,
    /// NetBSD exposes only the total blocks in and out per process, not the block size.
    pub(crate) block_size: u64,
}

mod inner;

impl SystemInfo {
    fn new() -> Self {
        let kd = Kvm::open();
        if kd.is_none() {
            sinf_debug!("kvm_openfiles failed, cannot retrieve processes information");
        }

        let mut si = SystemInfo {
            page_size: page_size(),
            kd,
            fscale: 0.,
            block_size: block_size().unwrap_or(512),
        };
        let mut fscale: c_int = 0;
        if !get_sys_value(&[libc::CTL_KERN, libc::KERN_FSCALE], &mut fscale) || fscale < 0 {
            sinf_debug!("failed to get fscale, cannot retrieve CPU usage information");
        } else {
            si.fscale = fscale as f32;
        }

        if si.page_size == 0 {
            sinf_debug!("failed to get page size, cannot retrieve memory information");
        }

        si
    }
}

fn get_now() -> u64 {
    SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map(|n| n.as_secs())
        .unwrap_or(0)
}
