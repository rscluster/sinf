use crate::sys::ffi::HandleWrapper;
use crate::sys::ffi::process::process_times;

#[inline]
pub(super) fn check_sub(a: u64, b: u64) -> u64 {
    if a < b { a } else { a - b }
}

#[inline]
fn compute_start(process_times: u64) -> u64 {
    // Seconds between the Windows epoch (1601-01-01) and the Linux epoch (1970-01-01).
    (process_times / 10_000_000).saturating_sub(11_644_473_600)
}

pub(super) fn get_start_and_run_time(handle: &HandleWrapper, now: u64) -> (u64, u64) {
    let process_times = process_times(handle).map_or(0, |times| times.creation);
    let start = compute_start(process_times);
    let run_time = check_sub(now, start);
    (start, run_time)
}
