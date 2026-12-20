use std::collections::HashSet;

use crate::Pid;
use crate::sys::ffi::process as ffi;

fn process_tasks(pid: Pid) -> Option<HashSet<Pid>> {
    let tids = ffi::thread_ids(pid.as_pid_t())?;
    let mut tasks = HashSet::with_capacity(tids.len());
    for tid in tids {
        let tid = usize::try_from(tid).ok()?;
        let task = Pid::from(tid);
        if usize::from(task) != tid {
            return None;
        }
        tasks.insert(task);
    }
    Some(tasks)
}

impl super::ProcessInner {
    pub(crate) fn tasks(&self) -> Option<&HashSet<Pid>> {
        self.tasks_cache
            .get_or_init(|| process_tasks(self.pid))
            .as_ref()
    }
}
