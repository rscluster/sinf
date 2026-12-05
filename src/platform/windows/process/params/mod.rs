use std::path::PathBuf;

use crate::sys::ffi::HandleWrapper;
use crate::sys::ffi::process::{ProcessParamsReader, module_file_name};
use crate::{Pid, ProcessRefreshKind};

use super::ProcessInner;

mod cmdline;
mod env;
mod paths;

use self::cmdline::get_cmd_line;
use self::env::get_proc_env;
use self::paths::{get_cwd_and_root, null_terminated_wchar_to_string};

pub(super) fn get_exe(process_handler: &HandleWrapper) -> Option<PathBuf> {
    let exe_buf = module_file_name(process_handler)?;

    Some(PathBuf::from(null_terminated_wchar_to_string(&exe_buf)))
}

fn has_anything_to_update(process: &ProcessInner, refresh_kind: ProcessRefreshKind) -> bool {
    refresh_kind.cmd().needs_update(|| process.cmd.is_empty())
        || refresh_kind
            .environ()
            .needs_update(|| process.environ.is_empty())
        || refresh_kind.cwd().needs_update(|| process.cwd.is_none())
        || refresh_kind.root().needs_update(|| process.root.is_none())
}

pub(super) fn get_process_params(
    process: &mut ProcessInner,
    refresh_kind: ProcessRefreshKind,
    refresh_parent: bool,
) {
    let has_anything_to_update = has_anything_to_update(process, refresh_kind);
    if !refresh_parent && !has_anything_to_update {
        return;
    }

    let Some(handle) = process.handle.as_ref().map(|handle| handle.as_ref()) else {
        return;
    };
    let Some(reader) = ProcessParamsReader::new(handle, refresh_parent) else {
        return;
    };

    if let Some(parent) = reader.parent_pid() {
        process.parent = parent.map(Pid::from_u32);
    }

    if !has_anything_to_update {
        return;
    }

    get_cmd_line(&reader, refresh_kind, &mut process.cmd);
    get_proc_env(&reader, refresh_kind, &mut process.environ);
    get_cwd_and_root(&reader, refresh_kind, &mut process.cwd, &mut process.root);
}
