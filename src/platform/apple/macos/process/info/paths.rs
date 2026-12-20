use crate::sys::ffi::process as ffi;

use super::super::ProcessInner;
use crate::ProcessRefreshKind;

pub(crate) fn get_cwd_root(process: &mut ProcessInner, refresh_kind: ProcessRefreshKind) {
    let cwd_needs_update = refresh_kind.cwd().needs_update(|| process.cwd.is_none());
    let root_needs_update = refresh_kind.root().needs_update(|| process.root.is_none());
    if !cwd_needs_update && !root_needs_update {
        return;
    }

    let Some(vnodepathinfo) = ffi::vnode_path_info(process.pid.as_pid_t()) else {
        sinf_debug!(
            "Failed to retrieve cwd and root for {}",
            process.pid.as_pid_t()
        );
        return;
    };
    if cwd_needs_update {
        process.cwd = ffi::vnode_path(&vnodepathinfo.pvi_cdir);
    }
    if root_needs_update {
        process.root = ffi::vnode_path(&vnodepathinfo.pvi_rdir);
    }
}
