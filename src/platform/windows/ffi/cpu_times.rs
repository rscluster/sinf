//! Per-processor CPU times via `SystemProcessorPerformanceInformation` (100 ns
//! units; `KernelTime` includes `IdleTime`, so total time is both summed).

use std::mem::size_of;

use windows::Wdk::System::SystemInformation::{
    NtQuerySystemInformation, SystemProcessorPerformanceInformation,
};
use windows::Win32::System::WindowsProgramming::SYSTEM_PROCESSOR_PERFORMANCE_INFORMATION;

/// `(IdleTime, KernelTime + UserTime)` per logical processor.
pub(crate) type ProcessorTimes = Vec<(i64, i64)>;

/// Returns the processor time counters for every logical processor.
pub(crate) fn processor_times() -> Option<ProcessorTimes> {
    let entry = size_of::<SYSTEM_PROCESSOR_PERFORMANCE_INFORMATION>();
    let mut capacity = 64usize;
    for _ in 0..3 {
        let mut buffer = vec![SYSTEM_PROCESSOR_PERFORMANCE_INFORMATION::default(); capacity];
        let bytes = (buffer.len() * entry) as u32;
        let mut written = 0u32;
        let status = unsafe {
            NtQuerySystemInformation(
                SystemProcessorPerformanceInformation,
                buffer.as_mut_ptr().cast(),
                bytes,
                &mut written,
            )
        };
        if status.is_ok() {
            let count = (written as usize / entry).min(buffer.len());
            return Some(
                buffer[..count]
                    .iter()
                    .map(|info| (info.IdleTime, info.KernelTime.saturating_add(info.UserTime)))
                    .collect(),
            );
        }
        let needed = (written as usize).div_ceil(entry);
        if needed <= capacity {
            return None;
        }
        capacity = needed;
    }
    None
}
