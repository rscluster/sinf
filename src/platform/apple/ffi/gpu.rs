#[cfg(all(
    target_os = "macos",
    feature = "system",
    not(feature = "apple-sandbox")
))]
use objc2_core_foundation::{CFArray, CFRetained};
use objc2_core_foundation::{CFData, CFDictionary, CFNumber, CFString, CFType};

use crate::sys::ffi::io_kit::IoObject;

/// Returns whether the registry entry's class code identifies it as a display controller.
pub(crate) fn is_gpu_device(device: &IoObject, class_code_key: &CFString) -> bool {
    device
        .property(class_code_key)
        .and_then(|property| property.downcast::<CFData>().ok())
        // Standard PCI layout in Open Firmware maps the class code to bytes [1] and [2], or to a
        // raw 32-bit integer where the high/mid bytes dictate the base class.
        .is_some_and(|data| matches!(data.to_vec().as_slice(), [_, _, 0x03, ..]))
}

pub(crate) fn property_u32(entry: &IoObject, key: &CFString, offset: usize) -> Option<u32> {
    let data = entry.property(key)?.downcast::<CFData>().ok()?;
    let bytes = data.to_vec();
    let end = offset.checked_add(4)?;
    let slice = bytes.get(offset..end)?;
    Some(u32::from_ne_bytes(slice.try_into().ok()?))
}

#[cfg(all(
    target_os = "macos",
    feature = "system",
    not(feature = "apple-sandbox")
))]
pub(crate) fn dictionary_u64(dict: &CFDictionary<CFString, CFType>, key: &CFString) -> Option<u64> {
    dict.get(key)?
        .downcast::<CFNumber>()
        .ok()?
        .as_i64()
        .map(|value| value as u64)
}

#[cfg(all(
    target_os = "macos",
    feature = "system",
    not(feature = "apple-sandbox")
))]
pub(crate) fn dictionary_array(
    dict: &CFDictionary<CFString, CFType>,
    key: &CFString,
) -> Option<CFRetained<CFArray<CFType>>> {
    let array = dict.get(key)?.downcast::<CFArray>().ok()?;
    // SAFETY: The array contains untyped CoreFoundation values.
    Some(unsafe { CFRetained::cast_unchecked::<CFArray<CFType>>(array) })
}

/// Reads a number from an untyped CF dictionary value.
pub(crate) fn dictionary_number(value: &CFType, key: &CFString) -> Option<i64> {
    let dict = value.downcast_ref::<CFDictionary>()?;
    // SAFETY: The value is a dictionary of string keys and number values (performance stats).
    let dict = unsafe { dict.cast_unchecked::<CFString, CFNumber>() };
    dict.get(key)?.as_i64()
}
