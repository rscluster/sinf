use objc2_core_foundation::{CFData, CFString};

pub(crate) fn pmgr_voltage_states() -> Option<Vec<u8>> {
    let iterator = crate::sys::ffi::io_kit::matching_services(c"AppleARMIODevice")?;
    let entry = iterator
        .into_iter()
        .find(|entry| entry.name().as_deref() == Some("pmgr"))?;

    let key = CFString::from_static_str("voltage-states5-sram");
    let data = entry.property(&key)?.downcast::<CFData>().ok()?;
    Some(data.to_vec())
}
