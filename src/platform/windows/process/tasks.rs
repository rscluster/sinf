use std::collections::HashSet;

use crate::Pid;
use crate::sys::ffi::process::thread_ids;

fn process_tasks(pid: Pid) -> Option<HashSet<Pid>> {
    thread_ids(pid)
        .filter(|ids| !ids.is_empty())
        .map(|ids| ids.into_iter().map(Pid::from_u32).collect())
}

impl super::ProcessInner {
    pub(crate) fn tasks(&self) -> Option<&HashSet<Pid>> {
        self.tasks_cache
            .get_or_init(|| process_tasks(self.pid))
            .as_ref()
    }
}
