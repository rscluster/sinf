use std::os::windows::process::ExitStatusExt;
use std::process::ExitStatus;

use crate::Pid;
use crate::sys::ffi::process::{
    exit_code, handle_count, is_process_running, open_process_synchronize, process_session_id,
    wait_for_process,
};

use super::ProcessInner;

impl ProcessInner {
    pub(crate) fn wait(&self) -> Option<ExitStatus> {
        let Some(handle) = self.get_handle() else {
            // The stored handle can be absent when the process was opened with
            // restricted rights. `PROCESS_SYNCHRONIZE` is still enough to wait.
            if let Some(sync_handle) = open_process_synchronize(self.pid) {
                let _ = wait_for_process(&sync_handle);
            } else {
                sinf_debug!("can't wait on this process so returning");
            }
            return None;
        };

        // `GetExitCodeProcess` stops returning "STILL_ACTIVE" as soon as the process starts exiting, but the process may take some time to finish.
        let mut need_fallback = true;
        match open_process_synchronize(self.pid) {
            Some(sync_handle) => {
                if !wait_for_process(&sync_handle) {
                    sinf_debug!("`WaitForSingleObject` failed. Using fallback");
                } else {
                    need_fallback = false;
                }
            }
            None => {
                sinf_debug!("OpenProcess with `PROCESS_SYNCHRONIZE` failed. Using fallback");
            }
        }
        if need_fallback {
            while is_process_running(handle) {
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
        }
        match exit_code(handle) {
            Some(exit_status) => Some(ExitStatus::from_raw(exit_status)),
            None => {
                sinf_debug!("failed to retrieve process exit status");
                None
            }
        }
    }

    pub(crate) fn session_id(&self) -> Option<Pid> {
        process_session_id(self.pid).map(|session_id| Pid(session_id as _))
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
        self.get_handle()
            .and_then(handle_count)
            .map(|count| count as _)
    }

    pub(crate) fn open_files_limit(&self) -> Option<usize> {
        crate::System::open_files_limit().ok()
    }

    #[cfg(feature = "gpu")]
    pub(crate) fn gpu_usage(&self) -> Option<f32> {
        self.gpu_info.gpu_usage
    }

    #[cfg(feature = "gpu")]
    pub fn gpu_memory(&self) -> Option<u64> {
        self.gpu_info.gpu_memory
    }
}
