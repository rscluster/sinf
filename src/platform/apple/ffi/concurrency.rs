use std::cell::UnsafeCell;
use std::collections::HashMap;

use crate::{Pid, Process};

/// Exclusive access to the process map used by parallel refreshes.
pub(crate) struct Wrap<'a>(UnsafeCell<&'a mut HashMap<Pid, Process>>);

impl<'a> Wrap<'a> {
    pub(crate) fn new(value: &'a mut HashMap<Pid, Process>) -> Self {
        Self(UnsafeCell::new(value))
    }

    /// Returns exclusive access to the process map.
    pub(crate) fn get(&self) -> &mut HashMap<Pid, Process> {
        // SAFETY: callers only access disjoint process entries while refreshing.
        unsafe { &mut *self.0.get() }
    }
}

// SAFETY: callers only access disjoint process entries while refreshing.
unsafe impl Send for Wrap<'_> {}
// SAFETY: see the `Send` impl.
unsafe impl Sync for Wrap<'_> {}
