use crate::{Error, Gid, Group, GroupInner};

impl GroupInner {
    pub(crate) fn new(id: crate::Gid, name: String) -> Self {
        Self { id, name }
    }

    pub(crate) fn id(&self) -> &crate::Gid {
        &self.id
    }

    pub(crate) fn name(&self) -> &str {
        &self.name
    }
}

#[cfg(not(any(target_os = "macos", target_os = "ios")))]
pub(crate) fn get_groups(groups: &mut Vec<crate::Group>) {
    use std::io::{BufRead, BufReader};
    use std::str::FromStr;

    groups.clear();

    let mut groups_map = std::collections::HashMap::with_capacity(10);

    // `getgrent` is not thread-safe on Linux.
    let Ok(file) = std::fs::File::open("/etc/group") else {
        sinf_debug!("failed to open `/etc/group`");
        return;
    };

    for line in BufReader::new(file).lines() {
        let Ok(line) = line else { continue };
        let mut parts = line.split(':');
        let Some(name) = parts.next() else { continue };
        if groups_map.contains_key(name) {
            continue;
        }
        parts.next(); // Skip the password field.
        let Some(gid) = parts.next().and_then(|v| libc::gid_t::from_str(v).ok()) else {
            continue;
        };
        // The next item is the comma-separated member list, which is unused and skipped.

        groups_map.insert(name.to_owned(), Gid(gid));
    }

    for (name, gid) in groups_map {
        groups.push(Group {
            inner: GroupInner::new(gid, name),
        });
    }
}

// On macOS and iOS, group enumeration shares process-wide libc state and is
// serialized by the FFI wrapper.
#[cfg(any(target_os = "macos", target_os = "ios"))]
pub(crate) fn get_groups(groups: &mut Vec<Group>) {
    groups.clear();

    let mut groups_map = std::collections::HashMap::with_capacity(10);

    for (name, gid) in crate::platform::unix::ffi::groups::group_entries() {
        if groups_map.contains_key(&name) {
            continue;
        }
        groups_map.insert(name, Gid(gid));
    }

    for (name, gid) in groups_map {
        groups.push(Group {
            inner: GroupInner::new(gid, name),
        });
    }
}

pub(crate) fn new_groups() -> Result<Vec<Group>, Error> {
    Ok(Vec::new())
}

#[cfg(test)]
mod tests {
    // A stale `EINTR` from an earlier call must not make `get_groups` loop forever.
    #[test]
    fn get_groups_ignores_stale_eintr() {
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            crate::platform::unix::ffi::utils::set_errno(libc::EINTR);
            let mut groups = Vec::new();
            super::get_groups(&mut groups);
            let _ = tx.send(groups.len());
        });
        let found = rx
            .recv_timeout(std::time::Duration::from_secs(10))
            .expect("get_groups did not return");
        assert!(found > 0);
    }
}
