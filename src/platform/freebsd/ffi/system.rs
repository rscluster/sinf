#[cfg(any(feature = "network", feature = "system"))]
/// Reads a sysctl value of exactly `size_of::<T>()` bytes.
pub(crate) fn get_sys_value<T: Sized>(mib: &[libc::c_int], value: &mut T) -> bool {
    let mut len = std::mem::size_of::<T>() as libc::size_t;
    let original = len;
    let ret = unsafe {
        libc::sysctl(
            mib.as_ptr(),
            mib.len() as _,
            value as *mut _ as *mut _,
            &mut len,
            std::ptr::null_mut(),
            0,
        )
    };
    if ret != 0 {
        return false;
    }
    assert_eq!(original, len, "invalid value size provided for {mib:?}");
    true
}

#[cfg(feature = "system")]
pub(crate) fn get_sys_value_array<T: Sized>(mib: &[libc::c_int], value: &mut [T]) -> bool {
    let mut len = std::mem::size_of_val(value) as libc::size_t;
    unsafe {
        libc::sysctl(
            mib.as_ptr(),
            mib.len() as _,
            value.as_mut_ptr() as *mut _,
            &mut len as *mut _,
            std::ptr::null_mut(),
            0,
        ) == 0
    }
}

#[cfg(feature = "system")]
pub(crate) fn get_sysctl_raw(
    mib: &[libc::c_int],
    data: *mut (),
    len: &mut libc::size_t,
) -> Option<()> {
    unsafe {
        if libc::sysctl(
            mib.as_ptr(),
            mib.len() as _,
            data as _,
            len,
            std::ptr::null_mut(),
            0,
        ) != 0
        {
            None
        } else {
            Some(())
        }
    }
}

#[cfg(feature = "system")]
pub(crate) fn get_sys_value_str(
    mib: &[libc::c_int],
    buf: &mut [libc::c_char],
) -> Option<std::ffi::OsString> {
    let mut len = std::mem::size_of_val(buf) as libc::size_t;
    unsafe {
        if libc::sysctl(
            mib.as_ptr(),
            mib.len() as _,
            buf.as_mut_ptr() as *mut _,
            &mut len,
            std::ptr::null_mut(),
            0,
        ) != 0
        {
            return None;
        }
    }
    Some(super::utils::c_buf_to_os_string(
        &buf[..len / std::mem::size_of::<libc::c_char>()],
    ))
}

#[cfg(any(feature = "component", feature = "system"))]
pub(crate) fn get_sys_value_by_name<T: Sized>(name: &[u8], value: &mut T) -> bool {
    let mut len = std::mem::size_of::<T>() as libc::size_t;
    let original = len;

    unsafe {
        libc::sysctlbyname(
            name.as_ptr() as *const libc::c_char,
            value as *mut _ as *mut _,
            &mut len,
            std::ptr::null_mut(),
            0,
        ) == 0
            && original == len
    }
}

#[cfg(any(feature = "disk", feature = "system"))]
pub(crate) fn get_sys_value_str_by_name(name: &[u8]) -> Option<String> {
    let mut size = 0;

    unsafe {
        if libc::sysctlbyname(
            name.as_ptr() as *const libc::c_char,
            std::ptr::null_mut(),
            &mut size,
            std::ptr::null_mut(),
            0,
        ) == 0
            && size > 0
        {
            let mut buf: Vec<libc::c_char> = vec![0; size as _];

            if libc::sysctlbyname(
                name.as_ptr() as *const libc::c_char,
                buf.as_mut_ptr() as *mut _,
                &mut size,
                std::ptr::null_mut(),
                0,
            ) == 0
                && size > 0
            {
                super::utils::c_buf_to_utf8_string(&buf)
            } else {
                None
            }
        } else {
            None
        }
    }
}

#[cfg(any(feature = "component", feature = "system"))]
pub(crate) fn get_nb_cpus() -> usize {
    let mut smp: libc::c_int = 0;
    let mut nb_cpus: libc::c_int = 1;

    unsafe {
        if !get_sys_value_by_name(b"kern.smp.active\0", &mut smp) {
            smp = 0;
        }
        if smp != 0 && (!get_sys_value_by_name(b"kern.smp.cpus\0", &mut nb_cpus) || nb_cpus < 1) {
            nb_cpus = 1;
        }
    }
    nb_cpus as usize
}

#[cfg(feature = "system")]
pub(crate) fn get_system_info(mib: &[libc::c_int]) -> Option<String> {
    let mut size = 0;

    unsafe {
        // First call to obtain the size.
        libc::sysctl(
            mib.as_ptr(),
            mib.len() as _,
            std::ptr::null_mut(),
            &mut size,
            std::ptr::null_mut(),
            0,
        );

        // Exit early if the size was not updated.
        if size != 0 {
            // Size the buffer appropriately.
            let mut buf: Vec<libc::c_char> = vec![0; size as _];

            if libc::sysctl(
                mib.as_ptr(),
                mib.len() as _,
                buf.as_mut_ptr() as _,
                &mut size,
                std::ptr::null_mut(),
                0,
            ) != -1
            {
                return super::utils::c_buf_to_utf8_string(&buf);
            }
        }
    }
    None
}

#[cfg(feature = "system")]
pub(crate) fn load_average() -> Option<[f64; 3]> {
    let mut loads = [0f64; 3];
    unsafe {
        if libc::getloadavg(loads.as_mut_ptr(), 3) == -1 {
            None
        } else {
            Some(loads)
        }
    }
}

#[cfg(feature = "system")]
pub(crate) fn now_secs() -> i64 {
    unsafe { libc::time(std::ptr::null_mut()) }
}

#[cfg(feature = "system")]
pub(crate) fn difftime(now: i64, earlier: u64) -> f64 {
    unsafe { libc::difftime(now as _, earlier as _) }
}
