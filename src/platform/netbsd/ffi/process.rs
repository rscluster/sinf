#![allow(dead_code, non_camel_case_types)]

use std::cell::UnsafeCell;
use std::collections::HashMap;
use std::ffi::{OsString, c_char, c_int, c_ulong, c_void};
use std::mem::MaybeUninit;
use std::ptr::NonNull;

use crate::{Pid, Process};

use super::system::{_POSIX2_LINE_MAX, KVM_NO_FILES, get_sys_value_osstr};
use super::utils::from_cstr_array;

pub(crate) const SIDL: u64 = 1;
pub(crate) const SACTIVE: u64 = 2;
pub(crate) const SDYING: u64 = 3;
pub(crate) const SSTOP: u64 = 4;
pub(crate) const SZOMB: u64 = 5;
pub(crate) const SDEAD: u64 = 6;

pub(crate) const LSIDL: i8 = 1;
pub(crate) const LSRUN: i8 = 2;
pub(crate) const LSSLEEP: i8 = 3;
pub(crate) const LSSTOP: i8 = 4;
pub(crate) const LSZOMB: i8 = 5;
pub(crate) const LSONPROC: i8 = 7;
pub(crate) const LSSUSPENDED: i8 = 8;

pub(crate) const L_SYSTEM: u64 = 0x00000200;
pub(crate) const P_SYSTEM: u64 = L_SYSTEM;

pub(crate) type kvm_t = c_void;

pub(crate) const KERN_PROC_PATHNAME: c_int = 5;
pub(crate) const KERN_PROC_CWD: c_int = 6;

#[link(name = "kvm")]
unsafe extern "C" {
    fn kvm_close(kd: *mut kvm_t);
    fn kvm_openfiles(
        a: *const c_char,
        b: *const c_char,
        c: *const c_char,
        kind: c_int,
        error: *mut c_char,
    ) -> *mut kvm_t;
    fn kvm_getlwps(
        kd: *mut kvm_t,
        pid: c_int,
        procaddr: c_ulong,
        elemsize: libc::size_t,
        count: *mut c_int,
    ) -> *mut libc::kinfo_lwp;
    fn kvm_getargv2(kd: *mut kvm_t, p: *const libc::kinfo_proc2, nchr: c_int) -> *mut *mut c_char;
    fn kvm_getenvv2(kd: *mut kvm_t, p: *const libc::kinfo_proc2, nchr: c_int) -> *mut *mut c_char;
    fn kvm_getproc2(
        kd: *mut kvm_t,
        op: c_int,
        arg: c_int,
        elemsize: libc::size_t,
        cnt: *mut c_int,
    ) -> *mut libc::kinfo_proc2;
}

// Required because `kinfo_proc2` does not implement `Send` (it contains pointers).
pub(crate) struct WrapMap<'a>(UnsafeCell<&'a mut HashMap<Pid, Process>>);

impl<'a> WrapMap<'a> {
    pub(crate) fn new(processes: &'a mut HashMap<Pid, Process>) -> Self {
        Self(UnsafeCell::new(processes))
    }

    #[allow(clippy::mut_from_ref)]
    pub(crate) fn get_mut(&self) -> &mut HashMap<Pid, Process> {
        // Safety: the FFI boundary guarantees that the map is only accessed from one thread at a
        // time.
        unsafe { &mut *self.0.get() }
    }
}

unsafe impl Send for WrapMap<'_> {}
unsafe impl Sync for WrapMap<'_> {}

#[repr(transparent)]
pub(crate) struct KInfoProc(libc::kinfo_proc2);

unsafe impl Send for KInfoProc {}
unsafe impl Sync for KInfoProc {}

impl std::ops::Deref for KInfoProc {
    type Target = libc::kinfo_proc2;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

pub(crate) struct Kvm {
    handle: NonNull<kvm_t>,
}

unsafe impl Send for Kvm {}
unsafe impl Sync for Kvm {}

impl Kvm {
    pub(crate) fn open() -> Option<Self> {
        let mut errbuf = MaybeUninit::<[c_char; _POSIX2_LINE_MAX]>::uninit();
        let handle = unsafe {
            kvm_openfiles(
                std::ptr::null(),
                std::ptr::null(),
                std::ptr::null(),
                KVM_NO_FILES,
                errbuf.as_mut_ptr() as *mut _,
            )
        };
        NonNull::new(handle).map(|handle| Self { handle })
    }

    pub(crate) fn processes(&self, op: c_int, arg: c_int) -> Option<ProcessList<'_>> {
        let mut count = 0;
        let kvm_procs = unsafe {
            kvm_getproc2(
                self.handle.as_ptr(),
                op,
                arg,
                std::mem::size_of::<libc::kinfo_proc2>(),
                &mut count,
            )
        };
        if count < 1 || kvm_procs.is_null() {
            return None;
        }

        // Safety: `kvm_getproc2` returned a valid array of `count` entries whose lifetime is tied
        // to this handle.
        let entries =
            unsafe { std::slice::from_raw_parts(kvm_procs as *const KInfoProc, count as usize) };
        Some(ProcessList { entries })
    }

    pub(crate) fn lwp_states(&self, kproc: &libc::kinfo_proc2) -> Option<Vec<i8>> {
        let mut nlwps = 0;
        let klwps = unsafe {
            kvm_getlwps(
                self.handle.as_ptr(),
                kproc.p_pid as c_int,
                kproc.p_paddr as c_ulong,
                std::mem::size_of::<libc::kinfo_lwp>(),
                &mut nlwps,
            )
        };
        if klwps.is_null() || nlwps < 1 {
            return None;
        }

        // Safety: `kvm_getlwps` returned a valid array of `nlwps` entries.
        let klwps = unsafe { std::slice::from_raw_parts(klwps, nlwps as usize) };
        Some(klwps.iter().map(|entry| entry.l_stat).collect())
    }

    pub(crate) fn argv(&self, kproc: &libc::kinfo_proc2) -> Vec<OsString> {
        from_cstr_array(unsafe { kvm_getargv2(self.handle.as_ptr(), kproc, 0) as _ })
    }

    pub(crate) fn environ(&self, kproc: &libc::kinfo_proc2) -> Vec<OsString> {
        from_cstr_array(unsafe { kvm_getenvv2(self.handle.as_ptr(), kproc, 0) as _ })
    }
}

impl Drop for Kvm {
    fn drop(&mut self) {
        unsafe {
            kvm_close(self.handle.as_ptr());
        }
    }
}

pub(crate) struct ProcessList<'a> {
    entries: &'a [KInfoProc],
}

impl<'a> ProcessList<'a> {
    pub(crate) fn as_slice(&self) -> &'a [KInfoProc] {
        self.entries
    }
}

pub(crate) fn process_path(pid: Pid, kind: c_int) -> Option<OsString> {
    let mut buffer = [0; libc::MAXPATHLEN as usize + 1];

    get_sys_value_osstr(
        &[libc::CTL_KERN, libc::KERN_PROC_ARGS, pid.0, kind],
        &mut buffer,
    )
}

pub(crate) fn thread_ids(pid: Pid) -> Option<Vec<Pid>> {
    let element_size = std::mem::size_of::<libc::kinfo_lwp>() as c_int;
    let mut mib = [
        libc::CTL_KERN,
        libc::KERN_LWP,
        pid.0 as c_int,
        element_size,
        0,
    ];
    let mut length = 0usize;
    if !super::system::get_sysctl_raw(&mib, std::ptr::null_mut(), &mut length) {
        return None;
    }
    if length == 0 {
        return Some(Vec::new());
    }

    let size = std::mem::size_of::<libc::kinfo_lwp>();
    let count = length / size + 5;
    mib[4] = count as c_int;
    let mut data: Vec<MaybeUninit<libc::kinfo_lwp>> = Vec::with_capacity(count);
    data.resize_with(count, MaybeUninit::uninit);
    let mut length = count * size;
    if !super::system::get_sysctl_raw(&mib, data.as_mut_ptr() as _, &mut length) {
        return None;
    }

    let count = length / size;
    // Safety: the successful `sysctl` call initialized the entries.
    let threads =
        unsafe { std::slice::from_raw_parts(data.as_ptr() as *const libc::kinfo_lwp, count) };
    Some(threads.iter().map(|thread| Pid(thread.l_lid)).collect())
}
