use std::ffi::{CStr, c_int};

#[cfg(any(target_os = "macos", target_os = "ios"))]
type GroupId = c_int;
#[cfg(not(any(target_os = "macos", target_os = "ios")))]
type GroupId = libc::gid_t;

pub(crate) fn group_name(id: libc::gid_t) -> Option<String> {
    const MAX_BUFFER: usize = 1 << 20;
    let mut buffer = vec![0u8; 2048];

    loop {
        let mut group = std::mem::MaybeUninit::<libc::group>::uninit();
        let mut result: *mut libc::group = std::ptr::null_mut();
        // SAFETY: `buffer` is writable for `buffer.len()` bytes, `group` points to
        // valid uninitialized storage, and `result` is a valid out-pointer.
        let ret = unsafe {
            libc::getgrgid_r(
                id as _,
                group.as_mut_ptr(),
                buffer.as_mut_ptr().cast(),
                buffer.len(),
                &mut result,
            )
        };

        match ret {
            0 => {
                // If no group has this ID, `result` is still NULL and must not be read.
                if result.is_null() {
                    return None;
                }
                let group = unsafe { group.assume_init() };
                // SAFETY: on success `gr_name` is a valid NUL-terminated string.
                let name = unsafe { CStr::from_ptr(group.gr_name) };
                return name.to_str().ok().map(str::to_owned);
            }
            libc::ERANGE => {
                let new_len = buffer.len().checked_mul(2)?;
                if new_len > MAX_BUFFER {
                    return None;
                }
                buffer.resize(new_len, 0);
            }
            libc::EINTR => continue,
            _ => return None,
        }
    }
}

pub(crate) fn user_group_ids(name: &CStr, group_id: libc::gid_t) -> Vec<libc::gid_t> {
    const MAX_GROUPS: usize = 1 << 20;

    let mut groups: Vec<GroupId> = Vec::with_capacity(256);

    let mut nb_groups = groups.capacity() as c_int;
    let mut old_nb_groups = nb_groups;
    loop {
        // SAFETY: `name` is a valid NUL-terminated string, `groups` points to
        // `nb_groups` writable entries, and `nb_groups` is a valid pointer.
        unsafe {
            if libc::getgrouplist(
                name.as_ptr(),
                group_id as _,
                groups.as_mut_ptr(),
                &mut nb_groups,
            ) == -1
            {
                // Prevent an infinite loop.
                if nb_groups <= 0 || old_nb_groups >= nb_groups {
                    sinf_debug!(
                        "getgrouplist failed but buffer size requested was not larger than existing buffer"
                    );
                    return Vec::new();
                }
                let requested = nb_groups as usize;
                if requested > MAX_GROUPS {
                    sinf_debug!("getgrouplist requested an unreasonable buffer size");
                    return Vec::new();
                }
                groups.reserve(requested);
                if groups.capacity() > MAX_GROUPS {
                    sinf_debug!("getgrouplist buffer grew past the supported limit");
                    return Vec::new();
                }
                // `reserve` may allocate more capacity than requested, which can overflow `c_int`.
                let Ok(capacity) = c_int::try_from(groups.capacity()) else {
                    sinf_debug!("getgrouplist buffer exceeds c_int");
                    return Vec::new();
                };
                nb_groups = capacity;
                old_nb_groups = nb_groups;
                continue;
            }
            if nb_groups < 0 || nb_groups as usize > groups.capacity() {
                sinf_debug!("getgrouplist returned an invalid group count");
                return Vec::new();
            }
            groups.set_len(nb_groups as usize);
            break;
        }
    }

    // macOS and iOS declare `getgrouplist` with `c_int` group IDs, while the
    // rest of the Unix backends use `gid_t`.
    #[cfg(any(target_os = "macos", target_os = "ios"))]
    let groups = groups
        .into_iter()
        .map(|group| group as libc::gid_t)
        .collect();
    groups
}
