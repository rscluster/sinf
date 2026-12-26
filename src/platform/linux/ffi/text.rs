use std::ffi::c_void;

unsafe extern "C" {
    fn memmem(
        haystack: *const c_void,
        haystacklen: usize,
        needle: *const c_void,
        needlelen: usize,
    ) -> *mut c_void;
}

/// Finds `needle` inside `haystack` with libc `memmem`.
pub(crate) fn find(haystack: &str, needle: &str) -> Option<usize> {
    let haystack_bytes = haystack.as_bytes();
    let needle_bytes = needle.as_bytes();
    if needle_bytes.is_empty() {
        return Some(0);
    }
    if needle_bytes.len() > haystack_bytes.len() {
        return None;
    }
    // SAFETY: both slices are valid for their lengths; memmem returns a
    // pointer into `haystack_bytes` or null.
    let found = unsafe {
        memmem(
            haystack_bytes.as_ptr().cast(),
            haystack_bytes.len(),
            needle_bytes.as_ptr().cast(),
            needle_bytes.len(),
        )
    };
    if found.is_null() {
        None
    } else {
        Some(found as usize - haystack_bytes.as_ptr() as usize)
    }
}
