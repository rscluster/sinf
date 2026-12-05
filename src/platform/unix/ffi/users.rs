use std::ffi::{CStr, c_int};

pub(crate) fn group_name(id: libc::gid_t) -> Option<String> {
    let mut buffer = Vec::with_capacity(2048);
    let mut g = std::mem::MaybeUninit::<libc::group>::uninit();
    let mut tmp_ptr: *mut libc::group = std::ptr::null_mut();
    let mut last_errno = 0;

    unsafe {
        loop {
            if retry_eintr!(set_to_0 => last_errno => libc::getgrgid_r(
                id as _,
                g.as_mut_ptr() as _,
                buffer.as_mut_ptr(),
                buffer.capacity() as _,
                &mut tmp_ptr as _
            )) != 0
            {
                // If memory was insufficient, enlarge the buffer.
                if last_errno == libc::ERANGE as libc::c_int {
                    // `set_len` must precede `Vec::reserve` for it to add capacity.
                    buffer.set_len(buffer.capacity());
                    buffer.reserve(2048);
                    continue;
                }
                return None;
            }
            break;
        }
        // If no group has this ID, `tmp_ptr` is still NULL and must not be read.
        if tmp_ptr.is_null() {
            return None;
        }
        let g = g.assume_init();
        CStr::from_ptr(g.gr_name).to_str().ok().map(str::to_owned)
    }
}

pub(crate) fn user_group_ids(name: &CStr, group_id: libc::gid_t) -> Vec<libc::gid_t> {
    let mut groups = Vec::with_capacity(256);

    let mut nb_groups = groups.capacity() as c_int;
    let mut old_nb_groups = nb_groups;
    loop {
        unsafe {
            if libc::getgrouplist(
                name.as_ptr(),
                group_id as _,
                groups.as_mut_ptr(),
                &mut nb_groups,
            ) == -1
            {
                // Prevent an infinite loop.
                if old_nb_groups >= nb_groups {
                    sinf_debug!(
                        "getgrouplist failed but buffer size requested was not larger than existing buffer"
                    );
                    return Vec::new();
                }
                groups.reserve(nb_groups as usize);
                // `reserve` may allocate more capacity than requested, which can overflow `c_int`.
                nb_groups = groups.capacity().try_into().unwrap_or(c_int::MAX);
                old_nb_groups = nb_groups;
                continue;
            }
            groups.set_len(nb_groups as _);
            return groups;
        }
    }
}
