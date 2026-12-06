use super::*;
use crate::MemoryDetails;
use crate::sys::ffi::system::performance_info;

pub(crate) fn memory_details(inner: &SystemInner) -> MemoryDetails {
    let mut details = MemoryDetails::basic(
        inner.total_memory(),
        inner.free_memory(),
        inner.available_memory(),
        inner.used_memory(),
        inner.total_swap(),
        inner.free_swap(),
        inner.used_swap(),
    );

    if let Some(info) = performance_info() {
        // `SystemCache` is expressed in pages.
        details.cached = info.system_cache.saturating_mul(info.page_size);
    }
    details
}
