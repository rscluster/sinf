//! Shared mutable access used while refreshing processes in parallel.
//!
//! The refresh pipeline updates a single process map from multiple rayon jobs.
//! Each job only touches a distinct PID once the map entry has been created,
//! and the GPU post-processing pass only reads parent entries that are no
//! longer being refreshed. A mutex would serialize the whole scan and change
//! the intended access pattern, so the aliasing invariant is encapsulated here
//! instead of being spread across the call sites.

use std::cell::UnsafeCell;

pub(crate) struct SharedMut<'a, T>(UnsafeCell<&'a mut T>);

impl<'a, T> SharedMut<'a, T> {
    pub(crate) fn new(value: &'a mut T) -> Self {
        Self(UnsafeCell::new(value))
    }

    pub(crate) fn get(&self) -> &'a mut T {
        // SAFETY: callers only access disjoint entries; see the module docs.
        unsafe { *self.0.get() }
    }
}

// SAFETY: `SharedMut` is only shared between jobs that follow the disjoint
// access invariant documented above.
unsafe impl<T> Send for SharedMut<'_, T> {}
// SAFETY: See the `Send` impl above.
unsafe impl<T> Sync for SharedMut<'_, T> {}
