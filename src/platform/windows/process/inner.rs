use std::ffi::OsString;
use std::str::FromStr;
use std::sync::Arc;

#[cfg(feature = "gpu")]
use crate::sys::cpu::Query;
use crate::{Pid, ProcessStatus, Signal};

use windows::Win32::Foundation::HANDLE;
use windows::Win32::System::Diagnostics::ToolHelp::PROCESSENTRY32W;
use windows::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS_EX};
use windows::Win32::System::Threading::{OpenProcess, PROCESS_TERMINATE, TerminateProcess};

use super::cpu::{CPUsageCalculationValues, compute_cpu_usage};
use super::disk::update_disk_usage;
#[cfg(feature = "gpu")]
use super::gpu::{GpuInfo, refresh_gpu};
use super::handle::get_process_handler;
use super::params::{get_exe, get_process_params};
use super::times::get_start_and_run_time;
use super::user::get_process_user_id;
use super::{ProcessInner, get_executable_path};

impl ProcessInner {
    pub(crate) fn new(pid: Pid, parent: Option<Pid>, now: u64, name: OsString) -> Self {
        let (handle, start_time, run_time) = if let Some(handle) = get_process_handler(pid) {
            let (start_time, run_time) = get_start_and_run_time(*handle, now);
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
            tasks_cache: Default::default(),
            #[cfg(feature = "gpu")]
            gpu_info: GpuInfo::new(),
        }
    }

    pub(crate) fn cgroup_limits(&self) -> Option<crate::CGroupLimits> {
        None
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
        if refresh_kind.memory() {
            let mut mem_info = PROCESS_MEMORY_COUNTERS_EX::default();
            if let Some(handle) = self.get_handle() {
                if let Err(_error) = unsafe {
                    GetProcessMemoryInfo(
                        handle,
                        &mut mem_info as *mut _ as *mut _,
                        std::mem::size_of_val::<PROCESS_MEMORY_COUNTERS_EX>(&mem_info) as _,
                    )
                } {
                    sinf_debug!("GetProcessMemoryInfo failed: {_error:?}");
                } else {
                    self.memory = mem_info.WorkingSetSize as _;
                    self.virtual_memory = mem_info.PrivateUsage as _;
                }
            }
        }
        unsafe {
            get_process_user_id(self, refresh_kind);
            get_process_params(self, refresh_kind, refresh_parent);
        }
        if refresh_kind.exe().needs_update(|| self.exe.is_none()) {
            unsafe {
                self.exe = match self.handle.as_ref() {
                    Some(handle) => get_exe(handle),
                    None => get_executable_path(self.pid),
                };
            }
        }
        #[cfg(feature = "gpu")]
        {
            refresh_gpu(self, refresh_kind, gpu_query);
        }
        self.run_time = now.saturating_sub(self.start_time());
        self.updated = true;
    }

    pub(crate) fn from_process_entry(entry: &PROCESSENTRY32W, now: u64) -> Self {
        let pid = Pid::from_u32(entry.th32ProcessID);
        let name = match OsString::from_str(
            String::from_utf16_lossy(&entry.szExeFile).trim_end_matches('\0'),
        ) {
            Ok(name) => name,
            Err(_) => format!("<no name> Process {pid}").into(),
        };
        let ppid = {
            if entry.th32ParentProcessID == 0 {
                // no parent pid
                None
            } else {
                Some(Pid::from_u32(entry.th32ParentProcessID))
            }
        };

        Self::new(pid, ppid, now, name)
    }

    pub(crate) fn get_handle(&self) -> Option<HANDLE> {
        self.handle.as_ref().map(|h| ***h)
    }

    pub(crate) fn kill_with(&self, signal: Signal) -> Option<bool> {
        crate::sys::system::convert_signal(signal)?;
        unsafe {
            let handle = OpenProcess(PROCESS_TERMINATE, false, self.pid.0 as u32).ok()?;
            let handle = crate::sys::utils::HandleWrapper::new(handle)?;
            TerminateProcess(*handle, 1).ok()?;
        }
        Some(true)
    }
}
