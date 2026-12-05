use crate::{
    Group,
    common::{Gid, Uid},
};
use std::ffi::CStr;

use super::ffi;

pub(crate) struct UserInner {
    pub(crate) uid: Uid,
    pub(crate) gid: Gid,
    pub(crate) name: String,
    c_user: Vec<u8>,
}

impl UserInner {
    pub(crate) fn new(uid: Uid, gid: Gid, name: String) -> Self {
        let mut c_user = name.as_bytes().to_vec();
        c_user.push(0);
        Self {
            uid,
            gid,
            name,
            c_user,
        }
    }

    pub(crate) fn id(&self) -> &Uid {
        &self.uid
    }

    pub(crate) fn group_id(&self) -> Option<Gid> {
        Some(self.gid)
    }

    pub(crate) fn name(&self) -> &str {
        &self.name
    }

    pub(crate) fn groups(&self) -> Vec<Group> {
        let Ok(name) = CStr::from_bytes_with_nul(&self.c_user) else {
            return Vec::new();
        };

        ffi::users::user_group_ids(name, self.gid.0)
            .into_iter()
            .filter_map(|group_id| {
                let name = ffi::users::group_name(group_id)?;
                Some(Group {
                    inner: crate::GroupInner::new(Gid(group_id as _), name),
                })
            })
            .collect()
    }
}

#[cfg(not(any(target_os = "macos", target_os = "ios")))]
pub(crate) fn get_users(users: &mut Vec<crate::User>) {
    use std::io::{BufRead, BufReader};
    use std::str::FromStr;

    fn filter(shell: &str, uid: libc::uid_t) -> bool {
        uid < 65536 && !shell.ends_with("/false") && !shell.ends_with("/uucico")
    }

    users.clear();

    // `getpwent`, `setpwent` and `endpwent` are not thread-safe, and the `getpwent_r` equivalent is not either.
    let Ok(file) = std::fs::File::open("/etc/passwd") else {
        sinf_debug!("failed to open `/etc/passwd`");
        return;
    };
    let mut users_map = std::collections::HashMap::with_capacity(10);

    for line in BufReader::new(file).lines() {
        let Ok(line) = line else { continue };
        let mut parts = line.split(':');
        let Some(name) = parts.next() else { continue };
        if users_map.contains_key(name) {
            continue;
        }
        parts.next(); // Skip the password field.
        let Some(uid) = parts.next().and_then(|v| libc::uid_t::from_str(v).ok()) else {
            continue;
        };
        let Some(gid) = parts.next().and_then(|v| libc::gid_t::from_str(v).ok()) else {
            continue;
        };
        parts.next(); // Skip the comment field.
        parts.next(); // Skip the directory field.
        let Some(shell) = parts.next() else { continue };

        if !filter(shell, uid) {
            continue;
        }
        users_map.insert(name.into(), (Uid(uid), Gid(gid)));
    }

    for (name, (uid, gid)) in users_map {
        users.push(crate::User {
            inner: UserInner::new(uid, gid, name),
        });
    }
}

#[cfg(not(any(target_os = "macos", target_os = "ios")))]
pub(crate) fn new_users() -> Result<Vec<crate::User>, crate::Error> {
    Ok(Vec::new())
}

#[cfg(test)]
mod tests {
    #[test]
    fn test_get_group_name() {
        // The call must not crash; `4242424` is assumed to match no existing group ID.
        assert_eq!(crate::platform::unix::ffi::users::group_name(4242424), None);
    }
}
