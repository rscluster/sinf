use std::ffi::{CStr, c_void};
use std::ptr;

use objc2_core_foundation::{
    CFArray, CFBoolean, CFDictionary, CFNumber, CFRetained, CFString, CFType,
};
use objc2_io_kit::{
    IOPSCopyPowerSourcesInfo, IOPSCopyPowerSourcesList, IOPSGetPowerSourceDescription,
    IOPSGetProvidingPowerSourceType, kIOPSBatteryHealthKey, kIOPSCurrentCapacityKey,
    kIOPSCurrentKey, kIOPSHardwareSerialNumberKey, kIOPSIsChargedKey, kIOPSIsChargingKey,
    kIOPSIsPresentKey, kIOPSMaxCapacityKey, kIOPSNameKey, kIOPSPowerSourceStateKey,
    kIOPSTemperatureKey, kIOPSTimeToEmptyKey, kIOPSTimeToFullChargeKey, kIOPSTransportTypeKey,
    kIOPSTypeKey, kIOPSVoltageKey,
};


pub(crate) struct RawPowerSource {
    pub(crate) name: String,
    pub(crate) source_state: Option<String>,
    pub(crate) is_charging: Option<bool>,
    pub(crate) is_charged: Option<bool>,
    pub(crate) is_present: Option<bool>,
    pub(crate) current_capacity: Option<i64>,
    pub(crate) max_capacity: Option<i64>,
    pub(crate) time_to_empty_minutes: Option<i64>,
    pub(crate) time_to_full_minutes: Option<i64>,
    pub(crate) voltage_mv: Option<i64>,
    pub(crate) current_ma: Option<i64>,
    pub(crate) temperature_c: Option<i64>,
    pub(crate) health: Option<String>,
    pub(crate) serial: Option<String>,
    pub(crate) source_type: Option<String>,
    pub(crate) transport_type: Option<String>,
}

pub(crate) struct RawPowerSources {
    pub(crate) sources: Vec<RawPowerSource>,
    pub(crate) providing_type: Option<String>,
}

fn cf_key(key: &CStr) -> Option<CFRetained<CFString>> {
    key.to_str().ok().map(CFString::from_str)
}

unsafe fn get_dict_value<T, F>(dict: &CFDictionary, key: &CStr, callback: F) -> Option<T>
where
    F: FnOnce(&CFType) -> Option<T>,
{
    let key = cf_key(key)?;
    let mut value = ptr::null();
    // SAFETY: `dict` is a valid CFDictionary and `key` is a valid CFString.
    if unsafe { dict.value_if_present(&*key as *const CFString as *const c_void, &mut value) } {
        // SAFETY: The dictionary value is a CoreFoundation object.
        let value = unsafe { &*value.cast::<CFType>() };
        callback(value)
    } else {
        None
    }
}

fn get_string(dict: &CFDictionary, key: &CStr) -> Option<String> {
    unsafe {
        get_dict_value(dict, key, |value| {
            value.downcast_ref::<CFString>().map(ToString::to_string)
        })
    }
}

fn get_bool(dict: &CFDictionary, key: &CStr) -> Option<bool> {
    unsafe {
        get_dict_value(dict, key, |value| {
            value.downcast_ref::<CFBoolean>().map(CFBoolean::as_bool)
        })
    }
}

fn get_i64(dict: &CFDictionary, key: &CStr) -> Option<i64> {
    unsafe {
        get_dict_value(dict, key, |value| {
            value.downcast_ref::<CFNumber>().and_then(CFNumber::as_i64)
        })
    }
}

pub(crate) fn power_sources() -> Option<RawPowerSources> {
    let blob = IOPSCopyPowerSourcesInfo()?;
    // SAFETY: `blob` is a valid CFTypeRef returned by IOPSCopyPowerSourcesInfo.
    let list = unsafe { IOPSCopyPowerSourcesList(Some(&*blob)) }?;
    // SAFETY: IOPSCopyPowerSourcesList returns a CFArray whose elements are CFTypeRefs.
    let list = unsafe { CFRetained::cast_unchecked::<CFArray<CFType>>(list) };

    let mut sources = Vec::new();
    for power_source in list.iter() {
        // SAFETY: `blob` and `power_source` come from the matching IOKit.ps calls.
        let Some(description) = (unsafe {
            IOPSGetPowerSourceDescription(Some(&*blob), Some(&*power_source))
        }) else {
            continue;
        };
        let Some(name) = get_string(&description, kIOPSNameKey) else {
            continue;
        };
        sources.push(RawPowerSource {
            name,
            source_state: get_string(&description, kIOPSPowerSourceStateKey),
            is_charging: get_bool(&description, kIOPSIsChargingKey),
            is_charged: get_bool(&description, kIOPSIsChargedKey),
            is_present: get_bool(&description, kIOPSIsPresentKey),
            current_capacity: get_i64(&description, kIOPSCurrentCapacityKey),
            max_capacity: get_i64(&description, kIOPSMaxCapacityKey),
            time_to_empty_minutes: get_i64(&description, kIOPSTimeToEmptyKey),
            time_to_full_minutes: get_i64(&description, kIOPSTimeToFullChargeKey),
            voltage_mv: get_i64(&description, kIOPSVoltageKey),
            current_ma: get_i64(&description, kIOPSCurrentKey),
            temperature_c: get_i64(&description, kIOPSTemperatureKey),
            health: get_string(&description, kIOPSBatteryHealthKey),
            serial: get_string(&description, kIOPSHardwareSerialNumberKey),
            source_type: get_string(&description, kIOPSTypeKey),
            transport_type: get_string(&description, kIOPSTransportTypeKey),
        });
    }

    // SAFETY: `blob` is a valid CFTypeRef returned by IOPSCopyPowerSourcesInfo.
    let providing_type = unsafe { IOPSGetProvidingPowerSourceType(Some(&*blob)) }
        .map(|value| value.to_string());

    Some(RawPowerSources {
        sources,
        providing_type,
    })
}
