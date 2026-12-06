use std::cell::UnsafeCell;
use std::collections::HashMap;
use std::ffi::{CStr, OsString, c_char, c_int};
use std::mem::MaybeUninit;
use std::path::PathBuf;
use std::ptr::{self, NonNull};

use crate::{Pid, Process};

use super::system::get_sysctl_raw;
use super::utils::from_cstr_array;

// Required because `kinfo_proc` does not implement `Send` (it contains pointers).
pub(crate) struct WrapMap<'a>(UnsafeCell<&'a mut HashMap<Pid, Process>>);

impl<'a> WrapMap<'a> {
    pub(crate) fn new(processes: &'a mut HashMap<Pid, Process>) -> Self {
        Self(UnsafeCell::new(processes))
    }

    pub(crate) fn get_mut(&self) -> &mut HashMap<Pid, Process> {
        // Safety: the FFI boundary guarantees that the map is only accessed from one thread at a
        // time.
        unsafe { &mut *self.0.get() }
    }
}

unsafe impl Send for WrapMap<'_> {}
unsafe impl Sync for WrapMap<'_> {}

#[repr(transparent)]
pub(crate) struct KInfoProc(libc::kinfo_proc);

unsafe impl Send for KInfoProc {}
unsafe impl Sync for KInfoProc {}

impl std::ops::Deref for KInfoProc {
    type Target = libc::kinfo_proc;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

pub(crate) struct Kvm {
    handle: NonNull<libc::kvm_t>,
}

unsafe impl Send for Kvm {}
unsafe impl Sync for Kvm {}

impl Kvm {
    pub(crate) fn open() -> Option<Self> {
        let mut errbuf = MaybeUninit::<[c_char; libc::_POSIX2_LINE_MAX as usize]>::uninit();

        let handle = unsafe {
            libc::kvm_openfiles(
                ptr::null(),
                c"/dev/null".as_ptr(),
                ptr::null(),
                0,
                errbuf.as_mut_ptr() as *mut _,
            )
        };

        NonNull::new(handle).map(|handle| Self { handle })
    }

    pub(crate) fn processes(&self, op: c_int, arg: c_int) -> Option<ProcessList<'_>> {
        let mut count = 0;
        let kvm_procs = unsafe { libc::kvm_getprocs(self.handle.as_ptr(), op, arg, &mut count) };
        if count < 1 || kvm_procs.is_null() {
            return None;
        }

        // Safety: `kvm_getprocs` returned a valid array of `count` entries whose lifetime is tied
        // to this handle.
        let entries =
            unsafe { std::slice::from_raw_parts(kvm_procs as *const KInfoProc, count as usize) };
        Some(ProcessList { entries })
    }

    pub(crate) fn argv(&self, kproc: &libc::kinfo_proc) -> Vec<OsString> {
        from_cstr_array(unsafe { libc::kvm_getargv(self.handle.as_ptr(), kproc, 0) as _ })
    }

    pub(crate) fn environ(&self, kproc: &libc::kinfo_proc) -> Vec<OsString> {
        from_cstr_array(unsafe { libc::kvm_getenvv(self.handle.as_ptr(), kproc, 0) as _ })
    }

    /// Returns `(used, total)` in pages.
    pub(crate) fn swap_info(&self) -> Option<(u64, u64)> {
        let mut swap = MaybeUninit::<libc::kvm_swap>::uninit();
        unsafe {
            let nswap = libc::kvm_getswapinfo(self.handle.as_ptr(), swap.as_mut_ptr(), 1, 0);
            if nswap < 0 {
                return None;
            }
            let swap = swap.assume_init();
            Some((swap.ksw_used as u64, swap.ksw_total as u64))
        }
    }
}

impl Drop for Kvm {
    fn drop(&mut self) {
        unsafe {
            libc::kvm_close(self.handle.as_ptr());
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

pub(crate) struct Procstat {
    handle: NonNull<libc::procstat>,
}

unsafe impl Send for Procstat {}
unsafe impl Sync for Procstat {}

impl Procstat {
    pub(crate) fn open() -> Option<Self> {
        NonNull::new(unsafe { libc::procstat_open_sysctl() }).map(|handle| Self { handle })
    }

    pub(crate) fn files(&self, kproc: &libc::kinfo_proc) -> Vec<ProcstatFile> {
        let mut files = Vec::new();
        unsafe {
            let head = libc::procstat_getfiles(
                self.handle.as_ptr(),
                kproc as *const _ as usize as *mut _,
                0,
            );
            if head.is_null() {
                return files;
            }

            let mut entry = (*head).stqh_first;
            while !entry.is_null() {
                let tmp = &*entry;
                let path = if tmp.fs_path.is_null() {
                    None
                } else {
                    CStr::from_ptr(tmp.fs_path).to_str().ok().map(PathBuf::from)
                };
                files.push(ProcstatFile {
                    flags: tmp.fs_uflags,
                    path,
                });
                entry = (*entry).next.stqe_next;
            }

            libc::procstat_freefiles(self.handle.as_ptr(), head);
        }
        files
    }
}

impl Drop for Procstat {
    fn drop(&mut self) {
        unsafe {
            libc::procstat_close(self.handle.as_ptr());
        }
    }
}

pub(crate) struct ProcstatFile {
    pub(crate) flags: c_int,
    pub(crate) path: Option<PathBuf>,
}

pub(crate) fn open_files(pid: Pid) -> Option<Vec<c_int>> {
    let mib = &[
        libc::CTL_KERN,
        libc::KERN_PROC,
        libc::KERN_PROC_FILEDESC,
        pid.0 as _,
    ];
    let mut len = 0;
    get_sysctl_raw(mib, ptr::null_mut(), &mut len)?;
    if len == 0 {
        return Some(Vec::new());
    }

    // Leave room for files opened between the two calls, as `kinfo_getfile` in FreeBSD's libutil
    // (freebsd/lib/libutil/kinfo_getfile.c) does.
    len = len * 4 / 3;
    let mut buffer = vec![0u64; len.div_ceil(std::mem::size_of::<u64>())];
    let mut len = buffer.len() * std::mem::size_of::<u64>();

    get_sysctl_raw(mib, buffer.as_mut_ptr() as _, &mut len)?;

    let mut current = buffer.as_ptr() as *const u8;
    let end = unsafe { current.add(len) };
    let mut descriptors = Vec::new();
    while current < end {
        let entry = current as *const libc::kinfo_file;
        // Safety: the kernel returned a sequence of `kinfo_file` records in the buffer.
        let struct_size = unsafe { std::ptr::addr_of!((*entry).kf_structsize).read_unaligned() };
        if struct_size <= 0 {
            break;
        }
        // Safety: same as above; the record is valid.
        let fd = unsafe { std::ptr::addr_of!((*entry).kf_fd).read_unaligned() };
        descriptors.push(fd);
        current = unsafe { current.add(struct_size as usize) };
    }
    Some(descriptors)
}

pub(crate) fn open_files_limit(pid: Pid) -> Option<u64> {
    let mib = &[
        libc::CTL_KERN,
        libc::KERN_PROC,
        libc::KERN_PROC_RLIMIT,
        pid.0 as _,
        libc::RLIMIT_NOFILE as _,
    ];

    let mut limit = MaybeUninit::<libc::rlimit>::uninit();
    let mut len = std::mem::size_of::<libc::rlimit>();

    get_sysctl_raw(mib, limit.as_mut_ptr() as _, &mut len)?;
    if len != std::mem::size_of::<libc::rlimit>() {
        return None;
    }

    let limit = unsafe { limit.assume_init() };
    Some(limit.rlim_cur as u64)
}

pub(crate) fn exe(pid: Pid) -> Option<OsString> {
    let mut buffer = [0; libc::PATH_MAX as usize + 1];

    super::system::get_sys_value_str(
        &[
            libc::CTL_KERN,
            libc::KERN_PROC,
            libc::KERN_PROC_PATHNAME,
            pid.0,
        ],
        &mut buffer,
    )
}

pub(crate) fn thread_ids(pid: Pid) -> Option<Vec<Pid>> {
    let mib = [
        libc::CTL_KERN,
        libc::KERN_PROC,
        libc::KERN_PROC_PID | libc::KERN_PROC_INC_THREAD,
        pid.0 as c_int,
    ];
    let mut length = 0usize;
    if super::system::get_sysctl_raw(&mib, ptr::null_mut(), &mut length).is_none() {
        return None;
    }
    if length == 0 {
        return Some(Vec::new());
    }

    let size = std::mem::size_of::<libc::kinfo_proc>();
    let count = length / size;
    let mut data: Vec<MaybeUninit<libc::kinfo_proc>> = Vec::with_capacity(count);
    data.resize_with(count, MaybeUninit::uninit);
    let mut length = count * size;
    super::system::get_sysctl_raw(&mib, data.as_mut_ptr() as _, &mut length)?;

    let count = length / size;
    // Safety: the successful `sysctl` call initialized the entries.
    let processes =
        unsafe { std::slice::from_raw_parts(data.as_ptr() as *const libc::kinfo_proc, count) };
    Some(
        processes
            .iter()
            .map(|process| Pid(process.ki_tid))
            .collect(),
    )
}
