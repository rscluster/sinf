use std::mem;
use std::ptr;

// `libc` exposes `mach_host_self` only on macOS, so iOS keeps a local binding.
#[cfg(not(target_os = "macos"))]
unsafe extern "C" {
    #[link_name = "mach_host_self"]
    fn mach_host_self_raw() -> libc::mach_port_t;
}

#[allow(deprecated)]
pub(crate) fn mach_task_self() -> libc::mach_port_t {
    unsafe { libc::mach_task_self() }
}

#[cfg(target_os = "macos")]
#[allow(deprecated)]
pub(crate) fn mach_host_self() -> libc::mach_port_t {
    unsafe { libc::mach_host_self() }
}

#[cfg(not(target_os = "macos"))]
pub(crate) fn mach_host_self() -> libc::mach_port_t {
    unsafe { mach_host_self_raw() }
}

#[cfg(all(target_os = "macos", not(feature = "apple-sandbox")))]
#[allow(deprecated)]
pub(crate) fn absolute_time() -> u64 {
    unsafe { libc::mach_absolute_time() }
}

#[cfg(all(target_os = "macos", not(feature = "apple-sandbox")))]
#[allow(deprecated)]
pub(crate) fn timebase_info() -> Option<(u32, u32)> {
    let mut info = libc::mach_timebase_info_data_t { numer: 0, denom: 0 };
    let result = unsafe { libc::mach_timebase_info(&mut info) };
    (result == libc::KERN_SUCCESS).then_some((info.numer, info.denom))
}

/// Owns a buffer returned by `host_processor_info(PROCESSOR_CPU_LOAD_INFO)`.
pub(crate) struct CpuData {
    data: *mut i32,
    len: usize,
    #[cfg(all(target_os = "macos", not(feature = "apple-sandbox")))]
    cpu_count: usize,
}

// SAFETY: The buffer is solely owned by this type and only read through `&self`.
unsafe impl Send for CpuData {}
// SAFETY: Same as `Send`.
unsafe impl Sync for CpuData {}

impl CpuData {
    pub(crate) fn empty() -> Self {
        Self {
            data: ptr::null_mut(),
            len: 0,
            #[cfg(all(target_os = "macos", not(feature = "apple-sandbox")))]
            cpu_count: 0,
        }
    }

    pub(crate) fn fetch(port: libc::mach_port_t) -> Option<Self> {
        let mut cpu_count = 0;
        let mut data: *mut i32 = ptr::null_mut();
        let mut len = 0;

        let result = unsafe {
            libc::host_processor_info(
                port,
                libc::PROCESSOR_CPU_LOAD_INFO,
                &mut cpu_count,
                &mut data,
                &mut len,
            )
        };

        if result != libc::KERN_SUCCESS || data.is_null() || len == 0 || cpu_count == 0 {
            return None;
        }

        Some(Self {
            data,
            len: len as usize,
            #[cfg(all(target_os = "macos", not(feature = "apple-sandbox")))]
            cpu_count: cpu_count as usize,
        })
    }

    #[cfg(all(target_os = "macos", not(feature = "apple-sandbox")))]
    pub(crate) fn cpu_count(&self) -> usize {
        self.cpu_count
    }

    pub(crate) fn state(&self, cpu_index: usize, state: libc::c_int) -> u32 {
        let Ok(state) = usize::try_from(state) else {
            return 0;
        };
        if state >= libc::CPU_STATE_MAX as usize {
            return 0;
        }
        let Some(index) = cpu_index
            .checked_mul(libc::CPU_STATE_MAX as usize)
            .and_then(|index| index.checked_add(state))
        else {
            return 0;
        };
        if index >= self.len {
            return 0;
        }
        unsafe { *self.data.add(index) as u32 }
    }

    pub(crate) fn same_allocation(&self, other: &Self) -> bool {
        ptr::eq(self.data, other.data)
    }
}

impl Drop for CpuData {
    fn drop(&mut self) {
        if self.data.is_null() {
            return;
        }
        let size = self.len.saturating_mul(mem::size_of::<i32>());
        unsafe {
            libc::vm_deallocate(mach_task_self(), self.data as libc::vm_address_t, size as _);
        }
        self.data = ptr::null_mut();
    }
}

pub(crate) fn vm_statistics(port: libc::mach_port_t) -> Option<libc::vm_statistics64> {
    let mut stat = unsafe { mem::zeroed::<libc::vm_statistics64>() };
    let mut count = libc::HOST_VM_INFO64_COUNT as _;
    let result = unsafe {
        libc::host_statistics64(
            port,
            libc::HOST_VM_INFO64,
            &mut stat as *mut libc::vm_statistics64 as *mut _,
            &mut count,
        )
    };
    (result == libc::KERN_SUCCESS).then_some(stat)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn state_rejects_out_of_range_indices() {
        let data = CpuData::empty();
        assert_eq!(data.state(0, -1), 0);
        assert_eq!(data.state(0, libc::CPU_STATE_MAX), 0);
        assert_eq!(data.state(usize::MAX, 0), 0);
    }
}
