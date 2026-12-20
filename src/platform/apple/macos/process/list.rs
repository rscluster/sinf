use crate::Pid;
use crate::sys::ffi::process as ffi;

pub(crate) fn get_proc_list() -> Option<Vec<Pid>> {
    let pids = ffi::all_pids()?;
    Some(
        pids.into_iter()
            .map(|pid| Pid::from(pid as usize))
            .collect(),
    )
}
