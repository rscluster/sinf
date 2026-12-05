use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt;

use crate::ProcessRefreshKind;
use crate::sys::ffi::process::ProcessParamsReader;

pub(super) fn get_proc_env(
    reader: &ProcessParamsReader,
    refresh_kind: ProcessRefreshKind,
    environ: &mut Vec<OsString>,
) {
    if !refresh_kind.environ().needs_update(|| environ.is_empty()) {
        return;
    }
    match reader.environment() {
        Some(raw_env) => {
            let Some(equals) = "=".encode_utf16().next() else {
                sinf_debug!("not found `=` while trying to parse proc variable");
                return;
            };
            environ.clear();
            let mut begin = 0;
            while let Some(offset) = raw_env[begin..].iter().position(|&c| c == 0) {
                let end = begin + offset;
                if raw_env[begin..end].contains(&equals) {
                    environ.push(OsString::from_wide(&raw_env[begin..end]));
                    begin = end + 1;
                } else {
                    break;
                }
            }
        }
        None => {
            sinf_debug!("get_proc_env failed to get data");
            environ.clear();
        }
    }
}
