use crate::sys::ffi::user::groups_for_user;
use crate::sys::sid::Sid;
use crate::{Gid, Group, GroupInner};

/// Returns the groups for a user.
pub(super) fn get_groups_for_user(username: &str) -> Vec<Group> {
    groups_for_user(username)
        .into_iter()
        .filter_map(|name| {
            let sid = Sid::from_account_name(&name);
            match sid {
                Some(sid) => Some(Group {
                    inner: GroupInner::new(Gid(sid), name),
                }),
                None => {
                    sinf_debug!("Failed to resolve the SID for group {name:?}");
                    None
                }
            }
        })
        .collect()
}
