use crate::sys::ffi::process::process_io_counters;

use super::ProcessInner;

pub(crate) fn update_disk_usage(p: &mut ProcessInner) {
    if let Some(handle) = p.get_handle() {
        if let Some((read_bytes, written_bytes)) = process_io_counters(handle) {
            p.old_read_bytes = p.read_bytes;
            p.old_written_bytes = p.written_bytes;
            p.read_bytes = read_bytes;
            p.written_bytes = written_bytes;
        } else {
            sinf_debug!("GetProcessIoCounters call failed on process {}", p.pid());
        }
    }
}
