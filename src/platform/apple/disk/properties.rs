use objc2_core_foundation::{
    CFDictionary, kCFURLVolumeAvailableCapacityForImportantUsageKey,
    kCFURLVolumeAvailableCapacityKey,
};

use crate::sys::ffi::disk::get_int_value;

pub(super) fn get_available_volume_space(disk_props: &CFDictionary) -> Option<u64> {
    // `AvailableCapacityForImportantUsage` is preferred over `AvailableCapacity` because it accounts for more of the system's properties, such as the trash and system-managed caches.
    get_int_value(
        disk_props,
        kCFURLVolumeAvailableCapacityForImportantUsageKey,
    )
    .filter(|bytes| *bytes != 0)
    .or_else(|| get_int_value(disk_props, kCFURLVolumeAvailableCapacityKey))
}
