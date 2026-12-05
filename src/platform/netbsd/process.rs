use crate::platform::unix::utils::realpath;
use crate::sys::ffi::process::{self, KInfoProc, Kvm, WrapMap};
use crate::{DiskUsage, Gid, Pid, Process, ProcessRefreshKind, ProcessStatus, Uid};

use super::ffi;
use super::utils::{c_buf_to_os_string, get_sys_value_by_name};
use std::ffi::OsString;
use std::fs::read_dir;
use std::path::{Path, PathBuf};

pub(crate) struct ProcessInner {
    pub(crate) name: OsString,
    pub(crate) cmd: Vec<OsString>,
    pub(crate) exe: Option<PathBuf>,
    pub(crate) pid: Pid,
    pub(crate) parent: Option<Pid>,
    pub(crate) environ: Vec<OsString>,
    pub(crate) cwd: Option<PathBuf>,
    pub(crate) root: Option<PathBuf>,
    pub(crate) memory: u64,
    pub(crate) virtual_memory: u64,
    pub(crate) updated: bool,
    pub(crate) cpu_usage: f32,
    pub(crate) start_time: u64,
    pub(crate) run_time: u64,
    pub(crate) status: ProcessStatus,
    pub(crate) user_id: Uid,
    pub(crate) effective_user_id: Uid,
    pub(crate) group_id: Gid,
    pub(crate) effective_group_id: Gid,
    pub(crate) read_bytes: u64,
    pub(crate) old_read_bytes: u64,
    pub(crate) written_bytes: u64,
    pub(crate) old_written_bytes: u64,
    pub(crate) accumulated_cpu_time: u64,
    pub(crate) exists: bool,
    tasks_cache: std::sync::OnceLock<Option<std::collections::HashSet<Pid>>>,
}

mod tasks;

impl ProcessInner {
    // Other methods live in `../system_common.rs`.

    pub(crate) fn disk_usage(&self) -> DiskUsage {
        DiskUsage {
            written_bytes: self.written_bytes.saturating_sub(self.old_written_bytes),
            total_written_bytes: self.written_bytes,
            read_bytes: self.read_bytes.saturating_sub(self.old_read_bytes),
            total_read_bytes: self.read_bytes,
        }
    }

    pub(crate) fn open_files(&self) -> Option<usize> {
        let open_files_dir = format!("/proc/{}/fd", self.pid);
        match read_dir(&open_files_dir) {
            Ok(entries) => Some(entries.count() as _),
            Err(_error) => {
                sinf_debug!("Failed to get open files in `{open_files_dir}`: {_error:?}");
                None
            }
        }
    }

    pub(crate) fn open_files_limit(&self) -> Option<usize> {
        let mut limit: libc::rlim_t = 0;

        if get_sys_value_by_name(
            format!("proc.{}.rlimit.descriptors.soft", self.pid.0).as_bytes(),
            &mut limit,
        ) {
            Some(limit as usize)
        } else {
            None
        }
    }
}

#[inline]
fn get_accumulated_cpu_time(kproc: &KInfoProc) -> u64 {
    // `p_rtime_*` is timeval-style seconds and microseconds; this returns milliseconds.
    kproc.p_rtime_sec as u64 * 1_000 + kproc.p_rtime_usec as u64 / 1_000
}

fn get_active_status(kd: &Kvm, kproc: &libc::kinfo_proc2) -> Option<ProcessStatus> {
    for state in kd.lwp_states(kproc)? {
        match state {
            ffi::LSONPROC => return Some(ProcessStatus::Run),
            ffi::LSRUN => return Some(ProcessStatus::Suspended),
            ffi::LSSLEEP => return Some(ProcessStatus::Sleep),
            ffi::LSSTOP => return Some(ProcessStatus::Stop),
            _ => {}
        }
    }
    None
}

fn update_proc_info(
    kproc: &KInfoProc,
    system_info: &super::system::SystemInfo,
    now: u64,
    refresh_kind: ProcessRefreshKind,
    proc_: &mut ProcessInner,
) {
    proc_.run_time = now.saturating_sub(proc_.start_time);

    if refresh_kind.cwd().needs_update(|| proc_.cwd.is_none()) {
        proc_.cwd = process::process_path(proc_.pid, ffi::KERN_PROC_CWD).map(PathBuf::from);
    }

    if refresh_kind.exe().needs_update(|| proc_.exe.is_none()) {
        proc_.exe = process::process_path(proc_.pid, ffi::KERN_PROC_PATHNAME).map(PathBuf::from);
    }

    if refresh_kind.disk_usage() {
        proc_.old_read_bytes = proc_.read_bytes;
        proc_.read_bytes = kproc.p_uru_inblock.saturating_mul(system_info.block_size);
        proc_.old_written_bytes = proc_.written_bytes;
        proc_.written_bytes = kproc.p_uru_oublock.saturating_mul(system_info.block_size);
    }

    if refresh_kind.cpu() {
        proc_.accumulated_cpu_time = get_accumulated_cpu_time(kproc);
    }

    let cmd_needs_update = refresh_kind.cmd().needs_update(|| proc_.cmd.is_empty());
    if proc_.name.is_empty() || cmd_needs_update {
        let cmd = match system_info.kd.as_ref() {
            Some(kd) => kd.argv(kproc),
            None => Vec::new(),
        };

        if !cmd.is_empty() {
            // First, try to retrieve the name from the command line.
            let p = Path::new(&cmd[0]);
            if let Some(name) = p.file_name() {
                name.clone_into(&mut proc_.name);
            }

            if cmd_needs_update {
                proc_.cmd = cmd;
            }
        }
        if proc_.name.is_empty() {
            // The name can be truncated because the `ki_comm` field is size-limited, so the command line is preferred whenever possible.
            proc_.name = c_buf_to_os_string(&kproc.p_comm);
        }
    }

    // Retrieve the values shared by new and existing processes.
    if refresh_kind.cpu() {
        proc_.cpu_usage = (100 * kproc.p_pctcpu) as f32 / system_info.fscale;
    }

    // Processes may be reparented.
    proc_.parent = if kproc.p_ppid != 0 {
        Some(Pid(kproc.p_ppid))
    } else {
        None
    };

    if let Some(kd) = system_info.kd.as_ref() {
        if refresh_kind
            .environ()
            .needs_update(|| proc_.environ.is_empty())
        {
            proc_.environ = kd.environ(kproc);
        }

        proc_.status = match kproc.p_realstat {
            ffi::SIDL => ProcessStatus::Idle,
            ffi::SSTOP => ProcessStatus::Stop,
            ffi::SZOMB => ProcessStatus::Zombie,
            ffi::SDEAD => ProcessStatus::Tracing,
            ffi::SACTIVE => get_active_status(kd, kproc)
                .unwrap_or(ProcessStatus::Unknown(kproc.p_realstat as _)),
            _ => ProcessStatus::Unknown(kproc.p_realstat as _),
        };
    }

    if refresh_kind.memory() {
        proc_.virtual_memory = kproc.p_vm_vsize as _;
        proc_.memory = (kproc.p_vm_rssize as u64).saturating_mul(system_info.page_size);
    }

    if refresh_kind.root().needs_update(|| proc_.root.is_none()) {
        proc_.root = realpath(format!("/proc/{}/root", proc_.pid));
    }

    proc_.updated = true;
}

pub(crate) fn get_process_data(
    kproc: &KInfoProc,
    wrap: &WrapMap,
    now: u64,
    refresh_kind: ProcessRefreshKind,
    system_info: &super::system::SystemInfo,
) -> Result<Option<Process>, ()> {
    if kproc.p_flag & (ffi::P_SYSTEM as i32) != 0 {
        // Filter out kernel threads.
        return Err(());
    }

    // FIXME: `ki_runtime` would provide the real run time (in microseconds).

    let start_time = kproc.p_ustart_sec as u64;

    if let Some(proc_) = wrap.get_mut().get_mut(&Pid(kproc.p_pid)) {
        let proc_ = &mut proc_.inner;
        proc_.updated = true;
        // A `start_time` different from the stored one means this is not the same process.
        if proc_.start_time == start_time {
            update_proc_info(kproc, system_info, now, refresh_kind, proc_);

            return Ok(None);
        }
    }

    // This is a new process, so more information is required.

    let mut inner = ProcessInner {
        pid: Pid(kproc.p_pid),
        parent: None,
        user_id: Uid(kproc.p_ruid),
        effective_user_id: Uid(kproc.p_uid),
        group_id: Gid(kproc.p_rgid),
        effective_group_id: Gid(kproc.p_gid),
        start_time,
        run_time: 0,
        cpu_usage: 0.,
        virtual_memory: 0,
        memory: 0,
        cwd: None,
        exe: None,
        name: OsString::new(),
        cmd: Vec::new(),
        root: None,
        environ: Vec::new(),
        status: ProcessStatus::Unknown(0),
        read_bytes: 0,
        old_read_bytes: 0,
        written_bytes: 0,
        old_written_bytes: 0,
        accumulated_cpu_time: 0,
        updated: true,
        exists: true,
        tasks_cache: Default::default(),
    };

    update_proc_info(kproc, system_info, now, refresh_kind, &mut inner);

    Ok(Some(Process { inner }))
}
