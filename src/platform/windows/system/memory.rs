use super::*;
use crate::sys::ffi::system::{memory_status, performance_info};

impl SystemInner {
    pub(crate) fn refresh_memory_specifics(&mut self, refresh_kind: MemoryRefreshKind) {
        if refresh_kind.ram()
            && let Some(status) = memory_status()
        {
            self.mem_total = status.total_phys;
            self.mem_available = status.avail_phys;
        }
        if refresh_kind.swap()
            && let Some(info) = performance_info()
        {
            let page_size = info.page_size;
            let physical_total = info.physical_total;
            let commit_limit = info.commit_limit;
            let commit_total = info.commit_total;
            self.swap_total = page_size.saturating_mul(commit_limit.saturating_sub(physical_total));
            self.swap_used = page_size.saturating_mul(commit_total.saturating_sub(physical_total));
        }
    }

    pub(crate) fn total_memory(&self) -> u64 {
        self.mem_total
    }

    pub(crate) fn free_memory(&self) -> u64 {
        // MEMORYSTATUSEX does not report free memory.
        self.mem_available
    }

    pub(crate) fn available_memory(&self) -> u64 {
        self.mem_available
    }

    pub(crate) fn used_memory(&self) -> u64 {
        self.mem_total.saturating_sub(self.mem_available)
    }

    pub(crate) fn total_swap(&self) -> u64 {
        self.swap_total
    }

    pub(crate) fn free_swap(&self) -> u64 {
        self.swap_total.saturating_sub(self.swap_used)
    }

    pub(crate) fn used_swap(&self) -> u64 {
        self.swap_used
    }
}
