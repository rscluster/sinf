use std::path::PathBuf;

use windows::Win32::System::Threading::{
    ABOVE_NORMAL_PRIORITY_CLASS, BELOW_NORMAL_PRIORITY_CLASS, HIGH_PRIORITY_CLASS,
    IDLE_PRIORITY_CLASS, NORMAL_PRIORITY_CLASS, REALTIME_PRIORITY_CLASS,
};

use crate::platform::windows::Sid;
use crate::sys::ffi::process::{
    process_affinity, process_integrity_level, process_io_counters, process_priority,
    process_token_groups,
};
use crate::{Gid, ProcessIo, ProcessNamespace, ProcessNetwork};

use super::ProcessInner;

impl ProcessInner {
    pub(crate) fn open_files_list(&self) -> Option<Vec<PathBuf>> {
        crate::sys::ffi::handles::open_files(self.pid)
    }

    pub(crate) fn priority(&self) -> Option<i32> {
        self.get_handle()
            .and_then(process_priority)
            .map(|priority| priority as i32)
    }

    pub(crate) fn nice(&self) -> Option<i32> {
        match self.priority()? {
            value if value == IDLE_PRIORITY_CLASS.0 as i32 => Some(19),
            value if value == BELOW_NORMAL_PRIORITY_CLASS.0 as i32 => Some(10),
            value if value == NORMAL_PRIORITY_CLASS.0 as i32 => Some(0),
            value if value == ABOVE_NORMAL_PRIORITY_CLASS.0 as i32 => Some(-5),
            value if value == HIGH_PRIORITY_CLASS.0 as i32 => Some(-10),
            value if value == REALTIME_PRIORITY_CLASS.0 as i32 => Some(-20),
            _ => None,
        }
    }

    pub(crate) fn affinity(&self) -> Option<Vec<usize>> {
        let (process_mask, _) = self.get_handle().and_then(process_affinity)?;
        let mut cpus = Vec::new();
        for bit in 0..usize::BITS as usize {
            if process_mask & (1usize << bit) != 0 {
                cpus.push(bit);
            }
        }
        Some(cpus)
    }

    pub(crate) fn io(&self) -> Option<ProcessIo> {
        let (read_bytes, write_bytes) = self.get_handle().and_then(process_io_counters)?;
        Some(ProcessIo {
            read_bytes,
            write_bytes,
            ..ProcessIo::default()
        })
    }

    pub(crate) fn namespaces(&self) -> Option<Vec<ProcessNamespace>> {
        None
    }

    pub(crate) fn security_context(&self) -> Option<String> {
        self.get_handle().and_then(process_integrity_level)
    }

    pub(crate) fn socket_inodes(&self) -> Option<Vec<u64>> {
        None
    }

    pub(crate) fn network_usage(&self) -> Option<ProcessNetwork> {
        let stats = crate::sys::ffi::tcp_stats::process_tcp_stats(self.pid)?;
        Some(ProcessNetwork {
            received_bytes: stats.received_bytes,
            transmitted_bytes: stats.transmitted_bytes,
            tcp_sockets: stats.tcp_sockets,
        })
    }

    pub(crate) fn supplementary_groups(&self) -> Option<Vec<Gid>> {
        let handle = self.get_handle()?;
        let sids = process_token_groups(handle)?;
        let groups = sids
            .into_iter()
            .filter_map(|sid| Sid::from_bytes(sid).map(Gid))
            .collect::<Vec<_>>();
        Some(groups)
    }

    pub(crate) fn thread_count(&self) -> Option<u32> {
        if self.thread_count > 0 {
            Some(self.thread_count)
        } else {
            self.tasks()
                .map(|tasks| tasks.len() as u32)
                .filter(|count| *count > 0)
        }
    }
}
