use std::ffi::OsString;
use std::mem;
use std::os::unix::ffi::OsStringExt;
use std::path::PathBuf;

use libc::c_int;

use crate::sys::ffi::process as ffi;
use crate::{Pid, ProcessRefreshKind};

mod cmdline;
mod paths;

use self::cmdline::{get_arguments, get_environ, get_exe};
pub(super) use self::paths::get_cwd_root;
use super::ProcessInner;

pub(super) fn get_task_info(pid: Pid) -> libc::proc_taskinfo {
    ffi::task_info(pid.0)
}

#[inline]
pub(super) fn check_if_pid_is_alive(pid: Pid, check_if_alive: bool) -> bool {
    // When iterating over all PIDs returned by `proc_listallpids`, there is no point in checking whether the process is alive, because it was just returned by that function.
    if !check_if_alive {
        return true;
    }
    if ffi::kill(pid.0, 0) {
        return true;
    }
    // `kill` failed, but not necessarily because the process is dead. An errno equal to ESRCH
    // means the process is dead.
    ffi::last_errno().is_some_and(|errno| errno != libc::ESRCH)
}

pub(super) fn get_bsd_info(pid: Pid) -> Option<libc::proc_bsdinfo> {
    ffi::bsd_info(pid.0)
}

pub(super) fn get_parent(info: &libc::proc_bsdinfo) -> Option<Pid> {
    match info.pbi_ppid as i32 {
        0 => None,
        p => Some(Pid(p)),
    }
}

/// Less efficient way to retrieve `exe` and `name`.
pub(super) fn get_exe_and_name_backup(
    process: &mut ProcessInner,
    refresh_kind: ProcessRefreshKind,
    force_check: bool,
) -> bool {
    let exe_needs_update = refresh_kind.exe().needs_update(|| process.exe.is_none());
    if !process.name.is_empty() && !exe_needs_update && !force_check {
        return true;
    }
    let Some(buffer) = ffi::pid_path(process.pid.0) else {
        return false;
    };
    let tmp = OsString::from_vec(buffer);
    let exe = PathBuf::from(tmp);
    if process.name.is_empty() {
        exe.file_name()
            .unwrap_or_default()
            .clone_into(&mut process.name);
    }
    if exe_needs_update {
        process.exe = Some(exe);
    }
    true
}

pub(super) fn get_process_infos(
    process: &mut ProcessInner,
    refresh_kind: ProcessRefreshKind,
) -> bool {
    // Layout of the `sysctl` KERN_PROCARGS2 buffer.
    let Some(proc_args) = ffi::process_args(process.pid.0) else {
        sinf_debug!(
            "couldn't get arguments and environment for PID {}",
            process.pid.0
        );
        return false;
    };

    if proc_args.len() < mem::size_of::<c_int>() {
        return false;
    }

    // Copy the number of arguments (`argc`) into `n_args`.
    let n_args = c_int::from_ne_bytes([proc_args[0], proc_args[1], proc_args[2], proc_args[3]]);

    // Skip `argc`.
    let proc_args = &proc_args[mem::size_of::<c_int>()..];

    let (exe, proc_args) = get_exe(proc_args);
    if process.name.is_empty() {
        exe.file_name()
            .unwrap_or_default()
            .clone_into(&mut process.name);
    }

    if refresh_kind.exe().needs_update(|| process.exe.is_none()) {
        process.exe = Some(exe.to_owned());
    }

    let environ_needs_update = refresh_kind
        .environ()
        .needs_update(|| process.environ.is_empty());
    let cmd_needs_update = refresh_kind.cmd().needs_update(|| process.cmd.is_empty());
    if !environ_needs_update && !cmd_needs_update {
        // Nothing else to do.
        return true;
    }
    let proc_args = get_arguments(&mut process.cmd, proc_args, n_args, cmd_needs_update);
    if environ_needs_update {
        get_environ(&mut process.environ, proc_args);
    }
    true
}
