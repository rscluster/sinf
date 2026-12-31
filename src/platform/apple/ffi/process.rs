use std::ffi::{CStr, OsStr, c_void};
use std::mem;
use std::os::unix::ffi::OsStrExt;
use std::path::PathBuf;
use std::ptr;

use libc::c_int;

pub(crate) fn all_pids() -> Option<Vec<libc::pid_t>> {
    const MAX_PIDS: usize = 1 << 20;

    let count = unsafe { libc::proc_listallpids(ptr::null_mut(), 0) };
    if count < 1 {
        return None;
    }

    let mut capacity = count as usize;
    loop {
        let size = capacity.checked_mul(mem::size_of::<libc::pid_t>())?;
        let size = c_int::try_from(size).ok()?;
        let mut pids = vec![0 as libc::pid_t; capacity];
        let written = unsafe { libc::proc_listallpids(pids.as_mut_ptr() as *mut c_void, size) };

        if written < 1 {
            return None;
        }
        let written = written as usize;
        if written < capacity {
            pids.truncate(written);
            return Some(pids);
        }
        if capacity >= MAX_PIDS {
            return None;
        }
        capacity = capacity.checked_mul(2)?;
    }
}

pub(crate) fn task_info(pid: libc::pid_t) -> libc::proc_taskinfo {
    let mut task_info = unsafe { mem::zeroed::<libc::proc_taskinfo>() };
    // If this fails, no memory information is available for this process, which is acceptable.
    unsafe {
        libc::proc_pidinfo(
            pid,
            libc::PROC_PIDTASKINFO,
            0,
            &mut task_info as *mut libc::proc_taskinfo as *mut c_void,
            mem::size_of::<libc::proc_taskinfo>() as _,
        );
    }
    task_info
}

pub(crate) fn bsd_info(pid: libc::pid_t) -> Option<libc::proc_bsdinfo> {
    let mut info = unsafe { mem::zeroed::<libc::proc_bsdinfo>() };
    let result = unsafe {
        libc::proc_pidinfo(
            pid,
            libc::PROC_PIDTBSDINFO,
            0,
            &mut info as *mut libc::proc_bsdinfo as *mut c_void,
            mem::size_of::<libc::proc_bsdinfo>() as _,
        )
    };

    (result == mem::size_of::<libc::proc_bsdinfo>() as c_int).then_some(info)
}

pub(crate) fn thread_info(pid: libc::pid_t) -> Option<libc::proc_threadinfo> {
    let mut info = unsafe { mem::zeroed::<libc::proc_threadinfo>() };
    let result = unsafe {
        libc::proc_pidinfo(
            pid,
            libc::PROC_PIDTHREADINFO,
            0,
            &mut info as *mut libc::proc_threadinfo as *mut c_void,
            mem::size_of::<libc::proc_threadinfo>() as _,
        )
    };

    (result as usize == mem::size_of::<libc::proc_threadinfo>()).then_some(info)
}

pub(crate) fn rusage_v2(pid: libc::pid_t) -> Option<libc::rusage_info_v2> {
    let mut usage = mem::MaybeUninit::<libc::rusage_info_v2>::uninit();
    let result =
        unsafe { libc::proc_pid_rusage(pid as _, libc::RUSAGE_INFO_V2, usage.as_mut_ptr() as _) };

    if result < 0 {
        None
    } else {
        Some(unsafe { usage.assume_init() })
    }
}

pub(crate) fn vnode_path_info(pid: libc::pid_t) -> Option<libc::proc_vnodepathinfo> {
    let mut info = unsafe { mem::zeroed::<libc::proc_vnodepathinfo>() };
    let result = unsafe {
        libc::proc_pidinfo(
            pid,
            libc::PROC_PIDVNODEPATHINFO,
            0,
            &mut info as *mut libc::proc_vnodepathinfo as *mut c_void,
            mem::size_of::<libc::proc_vnodepathinfo>() as _,
        )
    };

    (result as usize == mem::size_of::<libc::proc_vnodepathinfo>()).then_some(info)
}

pub(crate) fn vnode_path(node: &libc::vnode_info_path) -> Option<PathBuf> {
    if node.vip_vi.vi_stat.vst_dev == 0 {
        return None;
    }

    // `libc` exposes `vip_path` as `[[c_char; 32]; 32]` instead of the flat
    // `[c_char; MAXPATHLEN]` used by `proc_vnodepathinfo`, so read the whole
    // nested array as bytes.
    // SAFETY: `vip_path` is a valid, NUL-terminated MAXPATHLEN buffer.
    let raw = unsafe {
        std::slice::from_raw_parts(
            node.vip_path.as_ptr() as *const u8,
            mem::size_of_val(&node.vip_path),
        )
    };
    let path = CStr::from_bytes_until_nul(raw).ok()?;
    Some(PathBuf::from(OsStr::from_bytes(path.to_bytes())))
}

pub(crate) fn pid_path(pid: libc::pid_t) -> Option<Vec<u8>> {
    let mut buffer = vec![0u8; libc::PROC_PIDPATHINFO_MAXSIZE as usize];
    let result = unsafe {
        libc::proc_pidpath(
            pid,
            buffer.as_mut_ptr() as *mut _,
            libc::PROC_PIDPATHINFO_MAXSIZE as _,
        )
    };

    if result > 0 {
        buffer.truncate(result as usize);
        Some(buffer)
    } else {
        None
    }
}

/// Returns the raw `KERN_PROCARGS2` buffer (argc followed by the executable path, arguments and
/// environment, as NUL-separated bytes).
pub(crate) fn process_args(pid: libc::pid_t) -> Option<Vec<u8>> {
    const ARGS_GUESS: usize = 16 * 1024;
    const MAX_ARGV_BYTES: usize = 16 * 1024 * 1024;
    let mut mib = [libc::CTL_KERN as c_int, libc::KERN_PROCARGS2 as c_int, pid];

    let mut proc_args = vec![0u8; ARGS_GUESS];
    let mut size = ARGS_GUESS;
    // SAFETY: `mib` is a valid sysctl MIB and the buffer is writable for `size` bytes.
    let written = unsafe {
        libc::sysctl(
            mib.as_mut_ptr(),
            mib.len() as _,
            proc_args.as_mut_ptr() as *mut _,
            &mut size,
            ptr::null_mut(),
            0,
        )
    };
    if written == -1 || size >= ARGS_GUESS {
        let mut arg_max = 0;
        // SAFETY: query only writes the required buffer size into `arg_max`.
        unsafe {
            if libc::sysctl(
                mib.as_mut_ptr(),
                mib.len() as _,
                ptr::null_mut(),
                &mut arg_max,
                ptr::null_mut(),
                0,
            ) == -1
            {
                return None;
            }
        }
        if arg_max == 0 || arg_max > MAX_ARGV_BYTES {
            return None;
        }
        proc_args.resize(arg_max, 0);
        size = arg_max;
        // SAFETY: `proc_args` has room for `arg_max` bytes reported by the kernel.
        let mut written = size;
        if unsafe {
            libc::sysctl(
                mib.as_mut_ptr(),
                mib.len() as _,
                proc_args.as_mut_ptr() as *mut _,
                &mut written,
                ptr::null_mut(),
                0,
            )
        } == -1
        {
            return None;
        }
        size = written;
    }
    if size == 0 || size > MAX_ARGV_BYTES || size > proc_args.len() {
        return None;
    }
    proc_args.truncate(size);
    Some(proc_args)
}

pub(crate) fn list_fd_count(pid: libc::pid_t) -> Option<usize> {
    let size = unsafe { libc::proc_pidinfo(pid, libc::PROC_PIDLISTFDS, 0, ptr::null_mut(), 0) };

    if size < 0 {
        return None;
    }

    let mut buffer = vec![0u8; size as usize];
    let filled = unsafe {
        libc::proc_pidinfo(
            pid,
            libc::PROC_PIDLISTFDS,
            0,
            buffer.as_mut_ptr() as *mut c_void,
            size,
        )
    };

    if filled < 0 {
        None
    } else {
        Some(filled as usize / mem::size_of::<libc::proc_fdinfo>())
    }
}

const PROC_PIDLISTTHREADS: c_int = 6;

pub(crate) fn thread_ids(pid: libc::pid_t) -> Option<Vec<u64>> {
    let mut capacity = 64usize;
    loop {
        let mut buffer = vec![0u64; capacity];
        let size = (buffer.len() * mem::size_of::<u64>()).min(c_int::MAX as usize);
        let result = unsafe {
            libc::proc_pidinfo(
                pid,
                PROC_PIDLISTTHREADS,
                0,
                buffer.as_mut_ptr().cast(),
                size as c_int,
            )
        };

        if result <= 0 {
            return None;
        }

        let count = result as usize / mem::size_of::<u64>();
        if count < capacity {
            buffer.truncate(count);
            return Some(buffer);
        }
        capacity = capacity.saturating_mul(2);
    }
}

pub(crate) fn kill(pid: libc::pid_t, signal: libc::c_int) -> bool {
    unsafe { libc::kill(pid, signal) == 0 }
}

pub(crate) fn session_id(pid: libc::pid_t) -> Option<libc::pid_t> {
    let session_id = unsafe { libc::getsid(pid) };
    (session_id >= 0).then_some(session_id)
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::*;

    #[test]
    fn all_pids_contains_current_process() {
        let pids = all_pids().expect("process list");
        let pid = std::process::id() as libc::pid_t;
        assert!(pids.contains(&pid));
    }

    #[test]
    fn current_process_cwd_is_readable() {
        let pid = std::process::id() as libc::pid_t;
        let info = vnode_path_info(pid).expect("vnode path info");
        let cwd = vnode_path(&info.pvi_cdir);
        assert_eq!(cwd.as_deref(), std::env::current_dir().ok().as_deref());
    }
}
