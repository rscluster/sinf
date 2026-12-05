use super::*;

impl SystemInner {
    pub(crate) fn refresh_memory_specifics(&mut self, refresh_kind: MemoryRefreshKind) {
        if refresh_kind.swap()
            && let Some(usage) = ffi::system::swap_usage()
        {
            self.swap_total = usage.xsu_total;
            self.swap_free = usage.xsu_avail;
        }

        if refresh_kind.ram() {
            if self.mem_total < 1 {
                let mut mib = [libc::CTL_HW as _, libc::HW_MEMSIZE as _];
                if let Some(total) = ffi::system::sysctl_mib_u64(&mut mib) {
                    self.mem_total = total;
                }
            }

            if let Some(stat) = ffi::mach::vm_statistics(self.port) {
                // From the Apple XNU documentation: https://github.com/apple-oss-distributions/xnu/blob/main/doc/vm/memorystatus_notify.md#available-memory
                self.mem_available = u64::from(stat.active_count)
                    .saturating_add(u64::from(stat.inactive_count))
                    .saturating_add(u64::from(stat.free_count))
                    .saturating_mul(self.page_size_b);
                self.mem_used = u64::from(stat.internal_page_count)
                    .saturating_sub(u64::from(stat.purgeable_count))
                    .saturating_add(u64::from(stat.wire_count))
                    .saturating_add(u64::from(stat.compressor_page_count))
                    .saturating_mul(self.page_size_b);
                self.mem_free = u64::from(stat.free_count)
                    .saturating_sub(u64::from(stat.speculative_count))
                    .saturating_mul(self.page_size_b);
            }
        }
    }

    pub(crate) fn total_memory(&self) -> u64 {
        self.mem_total
    }

    pub(crate) fn free_memory(&self) -> u64 {
        self.mem_free
    }

    pub(crate) fn available_memory(&self) -> u64 {
        self.mem_available
    }

    pub(crate) fn used_memory(&self) -> u64 {
        self.mem_used
    }

    pub(crate) fn total_swap(&self) -> u64 {
        self.swap_total
    }

    pub(crate) fn free_swap(&self) -> u64 {
        self.swap_free
    }

    // TODO: verify this computation.
    pub(crate) fn used_swap(&self) -> u64 {
        self.swap_total - self.swap_free
    }
}
