use crate::platform::windows::Sid;
use crate::sys::ffi::process::process_user_sid;
use crate::{ProcessRefreshKind, Uid};

use super::ProcessInner;

pub(super) fn get_process_user_id(process: &mut ProcessInner, refresh_kind: ProcessRefreshKind) {
    if !refresh_kind
        .user()
        .needs_update(|| process.user_id.is_none())
    {
        return;
    }

    let Some(handle) = process.handle.as_ref() else {
        return;
    };

    // This check prevents a `Some` from being overwritten with a `None`.
    if let Some(uid) = process_user_sid(handle).and_then(Sid::from_bytes).map(Uid) {
        process.user_id = Some(uid);
    }
}
