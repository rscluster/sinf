use std::ffi::c_void;
use std::mem;
use std::ptr;

use libc::c_int;

fn sysctl(mib: &mut [c_int], value: *mut c_void, len: &mut usize) -> bool {
    unsafe {
        libc::sysctl(
            mib.as_mut_ptr(),
            mib.len() as _,
            value,
            len,
            ptr::null_mut(),
            0,
        ) == 0
    }
}

fn sysctlbyname(name: &[u8], value: *mut c_void, len: &mut usize) -> bool {
    unsafe { libc::sysctlbyname(name.as_ptr() as *const _, value, len, ptr::null_mut(), 0) == 0 }
}

pub(crate) fn sysctl_bytes_by_name(name: &[u8]) -> Option<Vec<u8>> {
    let mut len = 0;
    if !sysctlbyname(name, ptr::null_mut(), &mut len) || len == 0 {
        return None;
    }

    let mut buf = vec![0u8; len];
    if !sysctlbyname(name, buf.as_mut_ptr() as *mut c_void, &mut len) {
        return None;
    }
    buf.truncate(len);
    Some(buf)
}

pub(crate) fn sysctl_mib_bytes(mib: &mut [c_int]) -> Option<Vec<u8>> {
    let mut len = 0;
    if !sysctl(mib, ptr::null_mut(), &mut len) || len == 0 {
        return None;
    }

    let mut buf = vec![0u8; len];
    if !sysctl(mib, buf.as_mut_ptr() as *mut c_void, &mut len) {
        return None;
    }
    buf.truncate(len);
    Some(buf)
}

fn string_from_buf(mut buf: Vec<u8>) -> Option<String> {
    let end = buf.iter().position(|b| *b == 0).unwrap_or(buf.len());
    buf.truncate(end);
    String::from_utf8(buf).ok()
}

pub(crate) fn sysctl_string(name: &[u8]) -> Option<String> {
    string_from_buf(sysctl_bytes_by_name(name)?)
}

pub(crate) fn sysctl_u64(name: &[u8]) -> Option<u64> {
    let mut value = 0u64;
    let mut len = mem::size_of::<u64>();
    sysctlbyname(name, &mut value as *mut u64 as *mut c_void, &mut len).then_some(value)
}

pub(crate) fn sysctl_u32(name: &[u8]) -> Option<u32> {
    let mut value = 0u32;
    let mut len = mem::size_of::<u32>();
    sysctlbyname(name, &mut value as *mut u32 as *mut c_void, &mut len).then_some(value)
}

pub(crate) fn sysctl_i32(name: &[u8]) -> Option<i32> {
    let mut value = 0i32;
    let mut len = mem::size_of::<i32>();
    sysctlbyname(name, &mut value as *mut i32 as *mut c_void, &mut len).then_some(value)
}

pub(crate) fn sysctl_mib_u32(mib: &mut [c_int]) -> Option<u32> {
    let mut value = 0u32;
    let mut len = mem::size_of::<u32>();
    sysctl(mib, &mut value as *mut u32 as *mut c_void, &mut len).then_some(value)
}

pub(crate) fn sysctl_mib_u64(mib: &mut [c_int]) -> Option<u64> {
    let mut value = 0u64;
    let mut len = mem::size_of::<u64>();
    sysctl(mib, &mut value as *mut u64 as *mut c_void, &mut len).then_some(value)
}

pub(crate) fn swap_usage() -> Option<libc::xsw_usage> {
    let mut usage = unsafe { mem::zeroed::<libc::xsw_usage>() };
    let mut mib = [libc::CTL_VM as c_int, libc::VM_SWAPUSAGE as c_int];
    let mut len = mem::size_of::<libc::xsw_usage>();
    sysctl(
        &mut mib,
        &mut usage as *mut libc::xsw_usage as *mut c_void,
        &mut len,
    )
    .then_some(usage)
}

pub(crate) fn boot_time() -> Option<u64> {
    let mut boot_time = libc::timeval {
        tv_sec: 0,
        tv_usec: 0,
    };
    let mut len = mem::size_of::<libc::timeval>();
    let mut mib = [libc::CTL_KERN as c_int, libc::KERN_BOOTTIME as c_int];

    sysctl(
        &mut mib,
        &mut boot_time as *mut libc::timeval as *mut c_void,
        &mut len,
    )
    .then_some(boot_time.tv_sec as u64)
}

pub(crate) fn rlimit_nofile() -> Option<libc::rlim_t> {
    let mut limits = libc::rlimit {
        rlim_cur: 0,
        rlim_max: 0,
    };

    let result = unsafe { libc::getrlimit(libc::RLIMIT_NOFILE, &mut limits) };
    (result == 0).then_some(limits.rlim_cur)
}

pub(crate) fn load_average() -> Option<[f64; 3]> {
    let mut loads = [0f64; 3];
    let result = unsafe { libc::getloadavg(loads.as_mut_ptr(), 3) };
    (result != -1).then_some(loads)
}

pub(crate) fn now_seconds() -> i64 {
    unsafe { libc::time(ptr::null_mut()) }
}

pub(crate) fn page_size() -> u64 {
    unsafe { libc::sysconf(libc::_SC_PAGESIZE) as u64 }
}

#[cfg(all(target_os = "macos", not(feature = "apple-sandbox")))]
pub(crate) fn clock_ticks_per_sec() -> Option<i64> {
    let value = unsafe { libc::sysconf(libc::_SC_CLK_TCK) };
    (value != -1).then_some(value)
}

#[cfg(target_os = "macos")]
pub(crate) fn is_virtual_machine() -> Option<bool> {
    sysctl_u32(b"kern.hv_vmm_present\0").map(|value| value != 0)
}
