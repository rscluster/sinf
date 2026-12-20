use std::ffi::OsString;
use std::str::FromStr;
use std::sync::Arc;

use crate::sys::ffi::HandleWrapper;
#[cfg(feature = "gpu")]
use crate::sys::ffi::cpu::Query;
use crate::sys::ffi::process::{
    ProcessEntry, exit_code, open_process_handler, process_memory_info, terminate_process,
};
use crate::{Pid, ProcessStatus, Signal};
use windows::Win32::Foundation::STILL_ACTIVE;

use super::cpu::{CPUsageCalculationValues, compute_cpu_usage};
use super::disk::update_disk_usage;
#[cfg(feature = "gpu")]
use super::gpu::{GpuInfo, refresh_gpu};
use super::params::{get_exe, get_process_params};
use super::times::get_start_and_run_time;
use super::user::get_process_user_id;
use super::{ProcessInner, get_executable_path};

impl ProcessInner {
    pub(crate) fn new(pid: Pid, parent: Option<Pid>, now: u64, name: OsString) -> Self {
        let (handle, start_time, run_time) = if let Some(handle) = open_process_handler(pid) {
            let (start_time, run_time) = get_start_and_run_time(&handle, now);
            (Some(Arc::new(handle)), start_time, run_time)
        } else {
            (None, 0, 0)
        };
        Self {
            handle,
            name,
            pid,
            parent,
            user_id: None,
            cmd: Vec::new(),
            environ: Vec::new(),
            exe: None,
            cwd: None,
            root: None,
            status: ProcessStatus::Run,
            memory: 0,
            virtual_memory: 0,
            cpu_usage: 0.,
            cpu_calc_values: CPUsageCalculationValues::new(),
            start_time,
            run_time,
            updated: true,
            old_read_bytes: 0,
            old_written_bytes: 0,
            read_bytes: 0,
            written_bytes: 0,
            accumulated_cpu_time: 0,
            exists: true,
            thread_count: 0,
            tasks_cache: Default::default(),
            #[cfg(feature = "gpu")]
            gpu_info: GpuInfo::new(),
        }
    }

    pub(crate) fn cgroup_limits(&self) -> Option<crate::CGroupLimits> {
        None
    }

    /// Returns `true` when the OS reports a final exit code for this process.
    ///
    /// Toolhelp snapshots can briefly list a process that has already exited;
    /// without this check `refresh_processes` would keep reporting it.
    pub(crate) fn is_exited(&self) -> bool {
        self.get_handle()
            .and_then(exit_code)
            .is_some_and(|code| code != STILL_ACTIVE.0 as u32)
    }

    pub(crate) fn update(
        &mut self,
        refresh_kind: crate::ProcessRefreshKind,
        nb_cpus: u64,
        now: u64,
        refresh_parent: bool,
        nb_threads: u32,
        #[cfg(feature = "gpu")] gpu_query: &mut Option<Query>,
    ) {
        self.update_inner(
            refresh_kind,
            nb_cpus,
            now,
            refresh_parent,
            nb_threads,
            #[cfg(feature = "gpu")]
            Some(gpu_query),
        );
    }

    pub(crate) fn update_without_gpu(
        &mut self,
        refresh_kind: crate::ProcessRefreshKind,
        nb_cpus: u64,
        now: u64,
        refresh_parent: bool,
        nb_threads: u32,
    ) {
        self.update_inner(
            refresh_kind,
            nb_cpus,
            now,
            refresh_parent,
            nb_threads,
            #[cfg(feature = "gpu")]
            None,
        );
    }

    fn update_inner(
        &mut self,
        refresh_kind: crate::ProcessRefreshKind,
        nb_cpus: u64,
        now: u64,
        refresh_parent: bool,
        nb_threads: u32,
        #[cfg(feature = "gpu")] gpu_query: Option<&mut Option<Query>>,
    ) {
        self.thread_count = nb_threads;
        // A threadless process never exits: it is destroyed once every handle to it is closed, so holding one would keep it alive.
        if nb_threads == 0 {
            self.handle = None;
        }
        if refresh_kind.cpu() {
            compute_cpu_usage(self, nb_cpus);
        }
        if refresh_kind.disk_usage() {
            update_disk_usage(self);
        }
        if refresh_kind.memory()
            && let Some(handle) = self.get_handle()
            && let Some((memory, virtual_memory)) = process_memory_info(handle)
        {
            self.memory = memory;
            self.virtual_memory = virtual_memory;
        }
        get_process_user_id(self, refresh_kind);
        get_process_params(self, refresh_kind, refresh_parent);
        if refresh_kind.exe().needs_update(|| self.exe.is_none()) {
            self.exe = match self.handle.as_ref() {
                Some(handle) => get_exe(handle),
                None => get_executable_path(self.pid),
            };
        }
        #[cfg(feature = "gpu")]
        if let Some(gpu_query) = gpu_query {
            refresh_gpu(self, refresh_kind, gpu_query);
        }
        self.run_time = now.saturating_sub(self.start_time());
        self.updated = true;
    }

    pub(crate) fn from_process_entry(entry: &ProcessEntry, now: u64) -> Self {
        let pid = Pid::from_u32(entry.pid);
        let name = match OsString::from_str(&entry.exe_name) {
            Ok(name) => name,
            Err(_) => format!("<no name> Process {pid}").into(),
        };
        let ppid = {
            if entry.parent_pid == 0 {
                // no parent pid
                None
            } else {
                Some(Pid::from_u32(entry.parent_pid))
            }
        };

        Self::new(pid, ppid, now, name)
    }

    pub(crate) fn get_handle(&self) -> Option<&HandleWrapper> {
        self.handle.as_deref()
    }

    pub(crate) fn kill_with(&self, signal: Signal) -> Option<bool> {
        crate::sys::system::convert_signal(signal)?;
        terminate_process(self.pid)
    }
}
