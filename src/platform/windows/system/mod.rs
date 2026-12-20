use crate::{
    Cpu, CpuRefreshKind, Error, LoadAvg, MemoryRefreshKind, Pid, ProcessRefreshKind,
    ProcessesToUpdate,
};

use crate::sys::cpu::*;
use crate::{Process, ProcessInner};

use std::collections::HashMap;
use std::time::{Duration, SystemTime};

declare_signals! {
    (),
    Signal::Kill => (),
    _ => None,
}

#[doc = "Returns the list of the supported signals on this system (used by [`Process::kill_with`][crate::Process::kill_with])."]
pub const SUPPORTED_SIGNALS: &[crate::Signal] = supported_signals();
#[doc = "This is the minimum interval time used internally by `sinf` to refresh the CPU time. This value differs from one OS to another."]
pub const MINIMUM_CPU_UPDATE_INTERVAL: Duration = Duration::from_millis(200);

const WINDOWS_ELEVEN_BUILD_NUMBER: u32 = 22000;

pub(crate) struct SystemInner {
    process_list: HashMap<Pid, Process>,
    mem_total: u64,
    mem_available: u64,
    swap_total: u64,
    swap_used: u64,
    cpus: CpusWrapper,
    query: Option<Query>,
    #[cfg(feature = "gpu")]
    pub(crate) gpu_query: Option<Query>,
}

mod cpu;
mod cpu_details;
mod info;
mod inner;
mod memory;
mod memory_details;
mod process;
mod virtualization;

pub(crate) use self::cpu_details::cpu_details;
pub(crate) use self::memory_details::memory_details;
pub(crate) use self::virtualization::virtualization;

fn get_now() -> u64 {
    SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map(|n| n.as_secs())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests;
