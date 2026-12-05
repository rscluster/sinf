use std::collections::HashSet;

use crate::Pid;
use crate::sys::ffi::process;

fn process_tasks(pid: Pid) -> Option<HashSet<Pid>> {
    let threads = process::thread_ids(pid)?;
    Some(threads.into_iter().filter(|task| *task != pid).collect())
}

impl super::ProcessInner {
    pub(crate) fn tasks(&self) -> Option<&HashSet<Pid>> {
        self.tasks_cache
            .get_or_init(|| process_tasks(self.pid))
            .as_ref()
    }
}
