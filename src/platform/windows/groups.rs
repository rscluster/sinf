use crate::sys::ffi::user::local_group_names;
use crate::sys::sid::Sid;
use crate::{Error, Gid, Group, GroupInner};

impl GroupInner {
    pub(crate) fn new(id: Gid, name: String) -> Self {
        Self { id, name }
    }

    pub(crate) fn id(&self) -> &Gid {
        &self.id
    }

    pub(crate) fn name(&self) -> &str {
        &self.name
    }
}

pub(crate) fn get_groups(groups: &mut Vec<Group>) {
    groups.clear();

    for name in local_group_names() {
        if let Some(sid) = Sid::from_account_name(&name) {
            groups.push(Group {
                inner: GroupInner::new(Gid(sid), name),
            });
        } else {
            sinf_debug!("Failed to resolve the SID for group {name:?}");
        }
    }
}

pub(crate) fn new_groups() -> Result<Vec<Group>, Error> {
    Ok(Vec::new())
}

#[cfg(test)]
mod tests {
    use super::get_groups;
    use crate::Group;

    #[test]
    fn local_groups_have_security_identifiers() {
        let mut groups: Vec<Group> = Vec::new();
        get_groups(&mut groups);
        for group in &groups {
            assert!(
                !group.id().to_string().is_empty(),
                "group {:?} has no SID",
                group.name()
            );
        }
    }
}
