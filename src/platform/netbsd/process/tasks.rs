use std::collections::HashSet;
use std::mem::MaybeUninit;
use std::ptr;

use crate::Pid;

fn process_tasks(pid: Pid) -> Option<HashSet<Pid>> {
    let element_size = std::mem::size_of::<libc::kinfo_lwp>() as libc::c_int;
    let mut mib = [
        libc::CTL_KERN,
        libc::KERN_LWP,
        pid.0 as libc::c_int,
        element_size,
        0,
    ];
    let mut length = 0usize;
    unsafe {
        if libc::sysctl(
            mib.as_mut_ptr(),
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
    let size = std::mem::size_of::<libc::kinfo_lwp>();
    let count = length / size + 5;
    mib[4] = count as libc::c_int;
    let mut data = Vec::with_capacity(count);
    data.resize_with(count, MaybeUninit::uninit);
    let mut length = count * size;
    unsafe {
        if libc::sysctl(
            mib.as_mut_ptr(),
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
        let threads = std::slice::from_raw_parts(data.as_ptr() as *const libc::kinfo_lwp, count);
        Some(
            threads
                .iter()
                .map(|thread| Pid(thread.l_lid))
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
