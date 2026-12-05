use super::*;

impl SystemInner {
    pub(crate) fn new() -> Result<Self, Error> {
        let port = ffi::mach_host_self();

        Ok(Self {
            process_list: HashMap::with_capacity(200),
            mem_total: 0,
            mem_free: 0,
            mem_available: 0,
            mem_used: 0,
            swap_total: 0,
            swap_free: 0,
            page_size_b: ffi::system::page_size(),
            port,
            #[cfg(all(target_os = "macos", not(feature = "apple-sandbox")))]
            clock_info: crate::sys::macos::system::SystemTimeInfo::new(port),
            cpus: CpusWrapper::new(),
        })
    }

    pub(crate) fn cgroup_limits(&self) -> Option<crate::CGroupLimits> {
        None
    }
}
