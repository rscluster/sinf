use std::ffi::CStr;
use std::fs::File;
#[cfg(feature = "gpu")]
use std::mem::MaybeUninit;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};

pub(crate) fn open_dir(path: &CStr) -> Option<OwnedFd> {
    let fd = retry_eintr!(unsafe {
        libc::open(
            path.as_ptr(),
            libc::O_RDONLY | libc::O_PATH | libc::O_DIRECTORY | libc::O_CLOEXEC | libc::O_NOFOLLOW,
        )
    });
    if fd < 0 {
        sinf_debug!(
            "failed to open {path:?}: {:?}",
            std::io::Error::last_os_error()
        );
        return None;
    }
    // SAFETY: `fd` was just opened and is not owned elsewhere.
    Some(unsafe { OwnedFd::from_raw_fd(fd) })
}

pub(crate) fn open_file_at(dir_fd: &OwnedFd, name: &CStr) -> Option<File> {
    let fd = retry_eintr!(unsafe {
        libc::openat(
            dir_fd.as_raw_fd(),
            name.as_ptr(),
            libc::O_RDONLY | libc::O_CLOEXEC | libc::O_NOFOLLOW,
        )
    });
    if fd < 0 {
        sinf_debug!(
            "failed to open {name:?}: {:?}",
            std::io::Error::last_os_error()
        );
        None
    } else {
        // SAFETY: `fd` was just opened and is not owned elsewhere.
        Some(unsafe { File::from_raw_fd(fd) })
    }
}

pub(crate) fn read_link_at(dir_fd: &OwnedFd, name: &CStr, buf: &mut Vec<u8>) -> Option<()> {
    buf.clear();
    if buf.capacity() < 256 {
        buf.reserve(256);
    }
    loop {
        let read = retry_eintr!(unsafe {
            libc::readlinkat(
                dir_fd.as_raw_fd(),
                name.as_ptr(),
                buf.as_mut_ptr() as *mut _,
                buf.capacity(),
            )
        });
        if read < 0 {
            sinf_debug!(
                "failed to read link {name:?}: {:?}",
                std::io::Error::last_os_error(),
            );
            return None;
        }
        let read = read as usize;
        if read < buf.capacity() {
            // SAFETY: `readlinkat` initialized exactly the first `read` bytes.
            unsafe { buf.set_len(read) };
            return Some(());
        }
        // The link may have been truncated; retry with a larger buffer.
        buf.reserve(buf.capacity() * 2);
    }
}

pub(crate) fn kill(pid: i32, signal: i32) -> bool {
    // SAFETY: `kill` only uses the integer arguments.
    unsafe { libc::kill(pid, signal) == 0 }
}

pub(crate) fn session_id(pid: i32) -> Option<i32> {
    // SAFETY: `getsid` only uses the integer argument.
    let session_id = unsafe { libc::getsid(pid) };
    (session_id >= 0).then_some(session_id)
}

#[cfg(feature = "gpu")]
pub(crate) fn same_fd_table(pid1: i32, pid2: i32) -> bool {
    // FIXME: Remove once `libc` defines this constant.
    const KCMP_FILES: libc::c_int = 2;

    // SAFETY: `kcmp` only uses integer arguments and the requested comparison
    // does not dereference user memory.
    unsafe { libc::syscall(libc::SYS_kcmp, pid1, pid2, KCMP_FILES, 0, 0) == 0 }
}

#[cfg(feature = "gpu")]
pub(crate) struct Dir {
    fd: OwnedFd,
}

#[cfg(feature = "gpu")]
impl Dir {
    pub(crate) fn open_at(parent: &OwnedFd, name: &CStr) -> Option<Self> {
        let fd = retry_eintr!(unsafe {
            libc::openat(
                parent.as_raw_fd(),
                name.as_ptr(),
                libc::O_RDONLY | libc::O_NOFOLLOW | libc::O_DIRECTORY | libc::O_CLOEXEC,
            )
        });
        if fd < 0 {
            None
        } else {
            // SAFETY: `fd` was just opened and is not owned elsewhere.
            Some(Self {
                fd: unsafe { OwnedFd::from_raw_fd(fd) },
            })
        }
    }

    pub(crate) fn open_file(&self, name: &CStr) -> Option<File> {
        let fd = retry_eintr!(unsafe {
            libc::openat(self.fd.as_raw_fd(), name.as_ptr(), libc::O_RDONLY)
        });
        if fd < 0 {
            None
        } else {
            // SAFETY: `fd` was just opened and is not owned elsewhere.
            Some(unsafe { File::from_raw_fd(fd) })
        }
    }

    #[allow(clippy::unnecessary_cast)]
    pub(crate) fn char_device_major(&self, name: &CStr) -> Option<u32> {
        let mut stat = MaybeUninit::<libc::stat>::uninit();
        // SAFETY: `stat` points to valid writable memory.
        // Flags must be 0 so that the target of a symlink is inspected.
        if unsafe { libc::fstatat(self.fd.as_raw_fd(), name.as_ptr(), stat.as_mut_ptr(), 0) } != 0 {
            return None;
        }
        // SAFETY: initialized by the successful call above.
        let stat = unsafe { stat.assume_init() };
        if (stat.st_mode as u32 & libc::S_IFMT as u32) == libc::S_IFCHR as u32 {
            Some(libc::major(stat.st_rdev as libc::dev_t) as u32)
        } else {
            None
        }
    }

    pub(crate) fn entries<'a>(&'a self, buf: &'a mut Vec<u8>) -> Option<DirIter<'a>> {
        let read = self.read_entries(buf)?;
        Some(DirIter {
            read,
            pos: 0,
            dir: self,
            buf,
        })
    }

    fn read_entries(&self, buf: &mut Vec<u8>) -> Option<usize> {
        buf.clear();
        if buf.capacity() < 16_384 {
            buf.reserve(16_384);
        }
        // SAFETY: `buf` has at least `buf.capacity()` writable bytes of spare capacity.
        let read = unsafe {
            libc::syscall(
                libc::SYS_getdents64,
                self.fd.as_raw_fd(),
                buf.as_mut_ptr() as *mut _,
                buf.capacity() as libc::c_int,
            )
        };
        if read <= 0 {
            return None;
        }
        let read = read as usize;
        // SAFETY: the kernel initialized exactly `read` bytes in the allocation.
        unsafe { buf.set_len(read) };
        Some(read)
    }
}

#[cfg(feature = "gpu")]
pub(crate) struct DirIter<'a> {
    pos: usize,
    read: usize,
    dir: &'a Dir,
    // An array instead of a `Vec` causes unaligned memory errors while iterating the `dirent64` entries.
    buf: &'a mut Vec<u8>,
}

#[cfg(feature = "gpu")]
impl<'a> Iterator for DirIter<'a> {
    type Item = &'a CStr;

    fn next(&mut self) -> Option<Self::Item> {
        loop {
            if self.pos >= self.read {
                let read = self.dir.read_entries(self.buf)?;
                self.read = read;
                self.pos = 0;
            }
            // SAFETY: `pos` always points at a complete `dirent64` entry returned by the kernel.
            let dir_entry = unsafe { &*(self.buf.as_ptr().add(self.pos) as *const libc::dirent64) };
            self.pos += dir_entry.d_reclen as usize;

            // The name should contain only digits, but this filter also works well.
            if dir_entry.d_name[0] != b'.' as libc::c_char {
                // SAFETY: `d_name` is NUL-terminated by the kernel.
                return Some(unsafe { CStr::from_ptr(dir_entry.d_name.as_ptr()) });
            }
        }
    }
}
