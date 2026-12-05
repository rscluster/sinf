use std::collections::HashSet;

use crate::Pid;

const PROC_PIDLISTTHREADS: libc::c_int = 6;

fn process_tasks(pid: Pid) -> Option<HashSet<Pid>> {
    let mut capacity = 64usize;
    loop {
        let mut buffer = vec![0u64; capacity];
        let size = (buffer.len() * std::mem::size_of::<u64>()).min(libc::c_int::MAX as usize);
        let result = unsafe {
            libc::proc_pidinfo(
                pid.0,
                PROC_PIDLISTTHREADS,
                0,
                buffer.as_mut_ptr().cast(),
                size as libc::c_int,
            )
        };
        if result <= 0 {
            return None;
        }
        let count = result as usize / std::mem::size_of::<u64>();
        if count < capacity {
            let mut tasks = HashSet::with_capacity(count);
            for tid in buffer.into_iter().take(count) {
                let tid = usize::try_from(tid).ok()?;
                let task = Pid::from(tid);
                if usize::from(task) != tid {
                    return None;
                }
                tasks.insert(task);
            }
            return Some(tasks);
        }
        capacity = capacity.saturating_mul(2);
    }
}

impl super::ProcessInner {
    pub(crate) fn tasks(&self) -> Option<&HashSet<Pid>> {
        self.tasks_cache
            .get_or_init(|| process_tasks(self.pid))
            .as_ref()
    }
}
