#![allow(dead_code, non_camel_case_types)]

use libc::{c_char, c_int, c_long};

pub(crate) const KVM_NO_FILES: c_int = c_int::MIN;
pub(crate) const _POSIX2_LINE_MAX: usize = 2048;

pub(crate) const CTL_KERN: c_int = 1;
pub(crate) const CTL_VM: c_int = 2;
pub(crate) const CTL_VFS: c_int = 3;
pub(crate) const CTL_NET: c_int = 4;
pub(crate) const CTL_DEBUG: c_int = 5;
pub(crate) const CTL_HW: c_int = 6;

pub(crate) const HW_MACHINE: c_int = 1;
pub(crate) const HW_MODEL: c_int = 2;
pub(crate) const HW_NCPU: c_int = 3;
pub(crate) const HW_BYTEORDER: c_int = 4;
pub(crate) const HW_PHYSMEM: c_int = 5;
pub(crate) const HW_USERMEM: c_int = 6;
pub(crate) const HW_PAGESIZE: c_int = 7;
pub(crate) const HW_DISKNAMES: c_int = 8;
pub(crate) const HW_IOSTATS: c_int = 9;
pub(crate) const HW_MACHINE_ARCH: c_int = 10;
pub(crate) const HW_ALIGNBYTES: c_int = 11;
pub(crate) const HW_CNMAGIC: c_int = 12;
pub(crate) const HW_PHYSMEM64: c_int = 13;
pub(crate) const HW_USERMEM64: c_int = 14;
pub(crate) const HW_IOSTATNAMES: c_int = 15;
pub(crate) const HW_NCPUONLINE: c_int = 16;

pub(crate) const CP_USER: usize = 0;
pub(crate) const CP_NICE: usize = 1;
pub(crate) const CP_SYS: usize = 2;
pub(crate) const CP_INTR: usize = 3;
pub(crate) const CP_IDLE: usize = 4;
pub(crate) const CPUSTATES: usize = 5;

pub(crate) const VM_UVMEXP2: c_int = 5;

#[repr(C)]
pub(crate) struct uvmexp_sysctl {
    pub(crate) pagesize: i64,
    pub(crate) pagemask: i64,
    pub(crate) pageshift: i64,
    pub(crate) npages: i64,
    pub(crate) free: i64,
    pub(crate) active: i64,
    pub(crate) inactive: i64,
    pub(crate) paging: i64,
    pub(crate) wired: i64,
    pub(crate) zeropages: i64,
    pub(crate) reserve_pagedaemon: i64,
    pub(crate) reserve_kernel: i64,
    pub(crate) freemin: i64,
    pub(crate) freetarg: i64,
    pub(crate) inactarg: i64,
    pub(crate) wiredmax: i64,
    pub(crate) nswapdev: i64,
    pub(crate) swpages: i64,
    pub(crate) swpginuse: i64,
    pub(crate) swpgonly: i64,
    pub(crate) nswget: i64,
    pub(crate) unused1: i64,
    pub(crate) cpuhit: i64,
    pub(crate) cpumiss: i64,
    pub(crate) faults: i64,
    pub(crate) traps: i64,
    pub(crate) intrs: i64,
    pub(crate) swtch: i64,
    pub(crate) softs: i64,
    pub(crate) syscalls: i64,
    pub(crate) pageins: i64,
    pub(crate) swapins: i64,
    pub(crate) swapouts: i64,
    pub(crate) pgswapin: i64,
    pub(crate) pgswapout: i64,
    pub(crate) forks: i64,
    pub(crate) forks_ppwait: i64,
    pub(crate) forks_sharevm: i64,
    pub(crate) pga_zerohit: i64,
    pub(crate) pga_zeromiss: i64,
    pub(crate) zeroaborts: i64,
    pub(crate) fltnoram: i64,
    pub(crate) fltnoanon: i64,
    pub(crate) fltpgwait: i64,
    pub(crate) fltpgrele: i64,
    pub(crate) fltrelck: i64,
    pub(crate) fltrelckok: i64,
    pub(crate) fltanget: i64,
    pub(crate) fltanretry: i64,
    pub(crate) fltamcopy: i64,
    pub(crate) fltnamap: i64,
    pub(crate) fltnomap: i64,
    pub(crate) fltlget: i64,
    pub(crate) fltget: i64,
    pub(crate) flt_anon: i64,
    pub(crate) flt_acow: i64,
    pub(crate) flt_obj: i64,
    pub(crate) flt_prcopy: i64,
    pub(crate) flt_przero: i64,
    pub(crate) pdwoke: i64,
    pub(crate) pdrevs: i64,
    pub(crate) unused4: i64,
    pub(crate) pdfreed: i64,
    pub(crate) pdscans: i64,
    pub(crate) pdanscan: i64,
    pub(crate) pdobscan: i64,
    pub(crate) pdreact: i64,
    pub(crate) pdbusy: i64,
    pub(crate) pdpageouts: i64,
    pub(crate) pdpending: i64,
    pub(crate) pddeact: i64,
    pub(crate) anonpages: i64,
    pub(crate) filepages: i64,
    pub(crate) execpages: i64,
    pub(crate) colorhit: i64,
    pub(crate) colormiss: i64,
    pub(crate) ncolors: i64,
    pub(crate) bootpages: i64,
    pub(crate) poolpages: i64,
    pub(crate) countsyncone: i64,
    pub(crate) countsyncall: i64,
    pub(crate) anonunknown: i64,
    pub(crate) anonclean: i64,
    pub(crate) anondirty: i64,
    pub(crate) fileunknown: i64,
    pub(crate) fileclean: i64,
    pub(crate) filedirty: i64,
    pub(crate) fltup: i64,
    pub(crate) fltnoup: i64,
}

#[cfg(any(feature = "component", feature = "system"))]
pub(crate) fn get_sys_value<T: Sized>(mib: &[libc::c_int], value: &mut T) -> bool {
    let mut len = std::mem::size_of::<T>() as libc::size_t;
    unsafe {
        libc::sysctl(
            mib.as_ptr(),
            mib.len() as _,
            value as *mut _ as *mut _,
            &mut len,
            std::ptr::null_mut(),
            0,
        ) == 0
    }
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

#[cfg(any(feature = "disk", feature = "system"))]
pub(crate) fn get_sysctl_raw(mib: &[libc::c_int], data: *mut (), len: &mut libc::size_t) -> bool {
    unsafe {
        libc::sysctl(
            mib.as_ptr(),
            mib.len() as _,
            data as _,
            len,
            std::ptr::null_mut(),
            0,
        ) == 0
    }
}

#[cfg(feature = "system")]
pub(crate) fn get_sys_value_osstr(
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

#[cfg(feature = "system")]
pub(crate) fn get_sys_value_str(mib: &[libc::c_int]) -> Option<String> {
    let mut size = 0;

    unsafe {
        if libc::sysctl(
            mib.as_ptr(),
            mib.len() as _,
            std::ptr::null_mut(),
            &mut size,
            std::ptr::null_mut(),
            0,
        ) != 0
        {
            return None;
        }
        let mut buf: Vec<libc::c_char> = vec![0; size as _];

        if libc::sysctl(
            mib.as_ptr(),
            mib.len() as _,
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
    }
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

#[cfg(feature = "system")]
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
                sinf_debug!(
                    "failed to get value for key {:?}",
                    std::str::from_utf8(name)
                );
                None
            }
        } else {
            sinf_debug!("no value for key {:?}", std::str::from_utf8(name));
            None
        }
    }
}

#[cfg(any(feature = "component", feature = "system"))]
pub(crate) fn get_nb_cpus() -> usize {
    let mut nb_cpus: libc::c_int = 0;

    if !get_sys_value(&[libc::CTL_HW, HW_NCPUONLINE], &mut nb_cpus) || nb_cpus < 1 {
        nb_cpus = 1;
    }
    nb_cpus as usize
}

#[cfg(feature = "system")]
pub(crate) fn get_system_info(mib: &[c_int]) -> Option<String> {
    let mut size = 0;

    unsafe {
        // First call, used to get the size.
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
            // Set the buffer to the correct size.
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
pub(crate) fn memory_info() -> Option<uvmexp_sysctl> {
    let mib = [libc::CTL_VM, VM_UVMEXP2];
    let mut info = std::mem::MaybeUninit::<uvmexp_sysctl>::uninit();
    if !get_sys_value(&mib, &mut info) {
        return None;
    }
    // Safety: `get_sys_value` initialized the whole structure.
    Some(unsafe { info.assume_init() })
}

#[cfg(feature = "system")]
pub(crate) fn page_size() -> u64 {
    let page_size = unsafe { libc::sysconf(libc::_SC_PAGESIZE) };
    if page_size < 0 { 0 } else { page_size as _ }
}

#[cfg(feature = "system")]
pub(crate) fn block_size() -> Option<u64> {
    let mut block_size: c_long = 0;
    // `getbsize` is not thread-safe because it returns a `static char*`.
    unsafe {
        getbsize(std::ptr::null_mut(), &mut block_size);
    }
    (block_size > 0).then_some(block_size as u64)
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

#[link(name = "c")]
unsafe extern "C" {
    // Reads the user-preferred display block size (the `BLOCKSIZE` environment variable, or the system default `DEV_BSIZE` = 512).
    fn getbsize(headerlenp: *mut c_int, blocksizep: *mut c_long) -> *const c_char;
}
