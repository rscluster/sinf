use std::str::FromStr;

use crate::platform::unix::users::UserInner;
use crate::sys::ffi::users::{self, UserRecord};
use crate::{Error, Gid, Uid, User};

pub(crate) fn get_users(users: &mut Vec<User>) {
    users.clear();

    for record in users::local_users() {
        if let Some(user) = add_user(record) {
            users.push(user);
        }
    }
}

fn add_user(record: UserRecord) -> Option<User> {
    // FIXME: Avoid the `to_string` allocation made in `ffi::users`, perhaps by iterating over the
    // chars to build the integer, or by finding a way to obtain a `&str` from the `CFString`.
    let uid = libc::uid_t::from_str(&record.uid).ok()?;
    let gid = libc::gid_t::from_str(&record.gid).ok()?;

    Some(User {
        inner: UserInner::new(Uid(uid), Gid(gid), record.name),
    })
}

pub(crate) fn new_users() -> Result<Vec<User>, Error> {
    Ok(Vec::new())
}
