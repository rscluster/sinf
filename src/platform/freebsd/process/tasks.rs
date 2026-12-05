use std::collections::HashSet;
use std::mem::MaybeUninit;
use std::ptr;

use crate::Pid;

fn process_tasks(pid: Pid) -> Option<HashSet<Pid>> {
    let mib = [
        libc::CTL_KERN,
        libc::KERN_PROC,
        libc::KERN_PROC_PID | libc::KERN_PROC_INC_THREAD,
        pid.0 as libc::c_int,
    ];
    let mut length = 0usize;
    unsafe {
        if libc::sysctl(
            mib.as_ptr(),
            mib.len() as _,
            ptr::null_mut(),
            &mut length,
            ptr::null_mut(),
            0,
        ) != 0
        {
            return None;
        }
    }
    if length == 0 {
        return Some(HashSet::new());
    }
    let size = std::mem::size_of::<libc::kinfo_proc>();
    let count = length / size;
    let mut data = Vec::with_capacity(count);
    data.resize_with(count, MaybeUninit::uninit);
    let mut length = count * size;
    unsafe {
        if libc::sysctl(
            mib.as_ptr(),
            mib.len() as _,
            data.as_mut_ptr() as *mut _,
            &mut length,
            ptr::null_mut(),
            0,
        ) != 0
        {
            return None;
        }
        let count = length / size;
        let processes = std::slice::from_raw_parts(data.as_ptr() as *const libc::kinfo_proc, count);
        Some(
            processes
                .iter()
                .map(|process| Pid(process.ki_tid))
                .filter(|task| *task != pid)
                .collect(),
        )
    }
}

impl super::ProcessInner {
    pub(crate) fn tasks(&self) -> Option<&HashSet<Pid>> {
        self.tasks_cache
            .get_or_init(|| process_tasks(self.pid))
            .as_ref()
    }
}
