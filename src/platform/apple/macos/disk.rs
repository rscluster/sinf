use std::ffi::CStr;

use objc2_core_foundation::{CFDictionary, CFString};
use objc2_io_kit::kIOServicePlane;

use crate::DiskKind;
use crate::sys::ffi::disk::{get_int_value, get_str_value};
use crate::sys::ffi::io_kit::{self, IoObject};
use crate::sys::macos::ffi;

fn iterate_service_tree<T, F>(bsd_name: &CStr, key: &CFString, eval: F) -> Option<T>
where
    F: Fn(&IoObject, &CFDictionary) -> Option<T>,
{
    let iterator = io_kit::bsd_name_matching(bsd_name)?;

    for mut current_service_entry in iterator {
        // Note: This loop is required in a non-obvious way.
        loop {
            let Some(parent) = current_service_entry.parent(kIOServicePlane) else {
                break;
            };
            current_service_entry = parent;

            let Some(properties) = current_service_entry.property(key) else {
                continue;
            };
            let Ok(properties) = properties.downcast::<CFDictionary>() else {
                continue;
            };

            if let Some(result) = eval(&current_service_entry, &properties) {
                return Some(result);
            }
        }
    }

    None
}

pub(crate) fn get_disk_type(bsd_name: &CStr) -> Option<DiskKind> {
    let characteristics_string =
        CFString::from_static_str(ffi::kIOPropertyProtocolCharacteristicsKey);
    if let Some(disk_type) =
        iterate_service_tree(bsd_name, &characteristics_string, |_, properties| {
            let physical_interconnect_type = get_str_value(
                properties,
                Some(&CFString::from_static_str(
                    ffi::kIOPropertyPhysicalInterconnectTypeKey,
                )),
            )?;
            let physical_interconnect_location = get_str_value(
                properties,
                Some(&CFString::from_static_str(
                    ffi::kIOPropertyPhysicalInterconnectLocationKey,
                )),
            )?;

            if physical_interconnect_type.as_str()
                == ffi::kIOPropertyPhysicalInterconnectTypeVirtual
                && physical_interconnect_location.as_str() == ffi::kIOPropertyInterconnectFileKey
            {
                Some(DiskKind::DiskImage)
            } else if physical_interconnect_location.as_str() == ffi::kIOPropertyExternalKey {
                Some(DiskKind::External)
            } else {
                Some(DiskKind::Unknown(-1))
            }
        })
        && disk_type != DiskKind::Unknown(-1)
    {
        return Some(disk_type);
    }

    let characteristics_string =
        CFString::from_static_str(ffi::kIOPropertyDeviceCharacteristicsKey);

    iterate_service_tree(bsd_name, &characteristics_string, |_, properties| {
        let medium = get_str_value(
            properties,
            Some(&CFString::from_static_str(ffi::kIOPropertyMediumTypeKey)),
        )?;

        match medium.as_str() {
            _ if medium == ffi::kIOPropertyMediumTypeSolidStateKey => Some(DiskKind::SSD),
            _ if medium == ffi::kIOPropertyMediumTypeRotationalKey => Some(DiskKind::HDD),
            _ => Some(DiskKind::Unknown(-1)),
        }
    })
}

/// Returns the total number of bytes read and written by the specified disk.
pub(crate) fn get_disk_io(bsd_name: &CStr) -> Option<(u64, u64)> {
    let stat_string = CFString::from_static_str(ffi::kIOBlockStorageDriverStatisticsKey);

    iterate_service_tree(bsd_name, &stat_string, |parent_entry, properties| {
        if !parent_entry.conforms_to(c"IOBlockStorageDriver") {
            return None;
        }

        let read_bytes = get_int_value(
            properties,
            Some(&CFString::from_static_str(
                ffi::kIOBlockStorageDriverStatisticsBytesReadKey,
            )),
        )?;
        let written_bytes = get_int_value(
            properties,
            Some(&CFString::from_static_str(
                ffi::kIOBlockStorageDriverStatisticsBytesWrittenKey,
            )),
        )?;

        Some((read_bytes, written_bytes))
    })
}
