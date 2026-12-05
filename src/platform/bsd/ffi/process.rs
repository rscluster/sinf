pub(crate) fn kill_process(pid: crate::Pid, signal: libc::c_int) -> bool {
    unsafe { libc::kill(pid.0, signal) == 0 }
}

pub(crate) fn session_id(pid: crate::Pid) -> Option<crate::Pid> {
    unsafe {
        let session_id = libc::getsid(pid.0);
        if session_id < 0 {
            None
        } else {
            Some(crate::Pid(session_id))
        }
    }
}
