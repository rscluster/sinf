use std::ffi::OsString;

use crate::ProcessRefreshKind;
use crate::sys::ffi::process::{ProcessParamsReader, command_line_args};

pub(super) fn get_cmd_line(
    reader: &ProcessParamsReader,
    refresh_kind: ProcessRefreshKind,
    cmd_line: &mut Vec<OsString>,
) {
    if !refresh_kind.cmd().needs_update(|| cmd_line.is_empty()) {
        return;
    }
    match reader.command_line() {
        Some(buffer) => *cmd_line = command_line_args(&buffer),
        None => {
            sinf_debug!("get_cmd_line failed to get data");
            cmd_line.clear();
        }
    }
}
