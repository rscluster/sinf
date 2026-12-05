#[cfg(target_os = "android")]
use std::ffi::CStr;
use std::ffi::c_char;
use std::mem::MaybeUninit;

pub(crate) struct Uname {
    pub(crate) release: String,
    pub(crate) machine: String,
}

pub(crate) fn page_size() -> u64 {
    // SAFETY: `sysconf` only reads kernel parameters.
    unsafe { libc::sysconf(libc::_SC_PAGESIZE) as u64 }
}

pub(crate) fn clock_ticks() -> u64 {
    // SAFETY: `sysconf` only reads kernel parameters.
    unsafe { libc::sysconf(libc::_SC_CLK_TCK) as u64 }
}

pub(crate) fn boot_time_clock() -> Option<u64> {
    let mut time = MaybeUninit::<libc::timespec>::uninit();
    // SAFETY: `clock_gettime` writes a valid `timespec` on success.
    if unsafe { libc::clock_gettime(libc::CLOCK_BOOTTIME, time.as_mut_ptr()) } == 0 {
        // SAFETY: initialized by the successful call above.
        Some(unsafe { time.assume_init() }.tv_sec as u64)
    } else {
        None
    }
}

pub(crate) fn sysinfo_uptime() -> Option<u64> {
    let mut info = MaybeUninit::<libc::sysinfo>::uninit();
    // SAFETY: `sysinfo` writes a valid `sysinfo` on success.
    if unsafe { libc::sysinfo(info.as_mut_ptr()) } != 0 {
        return None;
    }
    // SAFETY: initialized by the successful call above.
    let info = unsafe { info.assume_init() };
    Some(if info.uptime < 1 {
        0
    } else {
        info.uptime as u64
    })
}

pub(crate) fn hostname() -> Option<String> {
    const MAX_HOSTNAME: usize = 256;
    let mut buffer = vec![0_u8; MAX_HOSTNAME];
    // SAFETY: the buffer is valid for `MAX_HOSTNAME` bytes.
    if unsafe { libc::gethostname(buffer.as_mut_ptr() as *mut c_char, buffer.len()) } != 0 {
        return None;
    }
    let end = buffer.iter().position(|byte| *byte == 0)?;
    String::from_utf8(buffer[..end].to_vec()).ok()
}

pub(crate) fn uname() -> Option<Uname> {
    let mut raw = MaybeUninit::<libc::utsname>::uninit();
    // SAFETY: `uname` writes a valid `utsname` on success.
    if unsafe { libc::uname(raw.as_mut_ptr()) } != 0 {
        return None;
    }
    // SAFETY: initialized by the successful call above.
    let info = unsafe { raw.assume_init() };
    let release = c_array_to_string(&info.release)?;
    let machine = c_array_to_string(&info.machine)?;
    Some(Uname { release, machine })
}

fn c_array_to_string(value: &[c_char]) -> Option<String> {
    let bytes = value
        .iter()
        .take_while(|value| **value != 0)
        .map(|value| *value as u8)
        .collect::<Vec<_>>();
    String::from_utf8(bytes).ok()
}

#[allow(clippy::unnecessary_cast)]
pub(crate) fn open_files_limit() -> Option<u64> {
    let mut limits = libc::rlimit {
        rlim_cur: 0,
        rlim_max: 0,
    };
    // SAFETY: `getrlimit` writes to a valid `rlimit`.
    if unsafe { libc::getrlimit(libc::RLIMIT_NOFILE, &mut limits) } == 0 {
        Some(limits.rlim_cur as u64)
    } else {
        None
    }
}

#[cfg(target_os = "android")]
pub(crate) fn system_property(name: &CStr) -> Option<String> {
    let mut value = vec![0_u8; libc::PROP_VALUE_MAX as usize];
    // SAFETY: the destination buffer is valid and large enough.
    let len =
        unsafe { libc::__system_property_get(name.as_ptr(), value.as_mut_ptr() as *mut c_char) };
    if len <= 0 {
        None
    } else {
        value.truncate(len as usize);
        String::from_utf8(value).ok()
    }
}
