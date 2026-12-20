use std::process::ExitStatus;

use crate::Pid;
use crate::sys::ffi::process as ffi;

use super::ProcessInner;

impl ProcessInner {
    pub(crate) fn wait(&self) -> Option<ExitStatus> {
        crate::platform::unix::utils::wait_process(self.pid)
    }

    pub(crate) fn session_id(&self) -> Option<Pid> {
        ffi::session_id(self.pid.as_pid_t()).map(|session| Pid::from(session as usize))
    }

    pub(crate) fn switch_updated(&mut self) -> bool {
        std::mem::replace(&mut self.updated, false)
    }

    pub(crate) fn set_nonexistent(&mut self) {
        self.exists = false;
    }

    pub(crate) fn exists(&self) -> bool {
        self.exists
    }

    pub(crate) fn open_files(&self) -> Option<usize> {
        ffi::list_fd_count(self.pid.as_pid_t())
    }
}
