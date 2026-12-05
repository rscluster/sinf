use crate::sys::ffi::user::{local_users, logon_sessions, primary_group_rid_for_account};
use crate::sys::sid::Sid;
use crate::{Error, Gid, Group, Uid, User};

mod groups;

use self::groups::get_groups_for_user;

pub(crate) struct UserInner {
    pub(crate) uid: Uid,
    pub(crate) gid: Option<Gid>,
    pub(crate) name: String,
    c_user_name: Option<String>,
    is_local: bool,
}

impl UserInner {
    fn new(
        uid: Uid,
        gid: Option<Gid>,
        name: String,
        c_name: Option<String>,
        is_local: bool,
    ) -> Self {
        Self {
            uid,
            gid,
            name,
            c_user_name: c_name,
            is_local,
        }
    }

    pub(crate) fn id(&self) -> &Uid {
        &self.uid
    }

    pub(crate) fn group_id(&self) -> Option<Gid> {
        self.gid.clone()
    }

    pub(crate) fn name(&self) -> &str {
        &self.name
    }

    pub(crate) fn groups(&self) -> Vec<Group> {
        if let (Some(c_user_name), true) = (&self.c_user_name, self.is_local) {
            get_groups_for_user(c_user_name)
        } else {
            Vec::new()
        }
    }
}

pub(crate) fn get_users(users: &mut Vec<User>) {
    users.clear();

    for entry in local_users() {
        let Some(sid) = Sid::from_bytes(entry.sid) else {
            continue;
        };

        // Prefer the account name derived from the SID, which is usually better, and fall back to the name supplied by
        let name = sid.account_name().unwrap_or_else(|| entry.name.clone());
        let gid = entry
            .primary_group_rid
            .and_then(|rid| sid.with_rid(rid))
            .map(Gid);
        users.push(User {
            inner: UserInner::new(Uid(sid), gid, name, Some(entry.name), true),
        });
    }

    // The first pass is complete; start the second.
    for session in logon_sessions() {
        if session.is_network {
            continue;
        }

        let Some(sid) = Sid::from_bytes(session.sid) else {
            continue;
        };

        if users.iter().any(|u| u.inner.uid.0 == sid) {
            continue;
        }

        // Prefer the account name derived from the SID, which is usually better, and fall back to the name supplied by
        let name = sid.account_name().or(session.user_name).unwrap_or_default();
        let gid = primary_group_rid_for_account(&name)
            .and_then(|rid| sid.with_rid(rid))
            .map(Gid);
        users.push(User {
            inner: UserInner::new(Uid(sid), gid, name, None, false),
        });
    }
}

pub(crate) fn new_users() -> Result<Vec<User>, Error> {
    Ok(Vec::new())
}
