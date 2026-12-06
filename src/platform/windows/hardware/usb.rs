use std::collections::HashSet;

use crate::hardware::UsbDevice;

use super::device::{DeviceEntry, present_devices};

pub(super) fn load() -> Vec<UsbDevice> {
    let mut seen = HashSet::new();
    present_devices()
        .iter()
        .filter_map(parse_device)
        .filter(|device| {
            seen.insert((
                device.bus,
                device.device,
                device.vendor_id,
                device.product_id,
            ))
        })
        .collect()
}

fn parse_device(device: &DeviceEntry) -> Option<UsbDevice> {
    let id = device
        .hardware_ids
        .iter()
        .find(|id| id.starts_with("USB\\"))?;
    let vendor_id = parse_component(id, "VID_")?;
    let product_id = parse_component(id, "PID_")?;
    let bus = device.bus_number.unwrap_or(0) as u8;
    let address = device.address.unwrap_or(0) as u8;
    let serial = id
        .split('\\')
        .nth(2)
        .filter(|value| !value.is_empty() && !value.contains('&'))
        .map(str::to_owned);

    Some(UsbDevice {
        bus,
        device: address,
        vendor_id,
        product_id,
        manufacturer: device.manufacturer.clone(),
        product: device.description.clone(),
        serial,
        class: 0,
        speed: None,
        version: None,
        driver: device.driver.clone(),
    })
}

fn parse_component(id: &str, component: &str) -> Option<u16> {
    id.split(['\\', '&'])
        .find_map(|part| part.strip_prefix(component))
        .and_then(|value| value.get(..4))
        .and_then(|value| u16::from_str_radix(value, 16).ok())
}

#[cfg(test)]
mod tests {
    use super::parse_component;

    #[test]
    fn parses_usb_vid_pid() {
        let id = r"USB\VID_046D&PID_C52B\5&123456&0&1";
        assert_eq!(parse_component(id, "VID_"), Some(0x046D));
        assert_eq!(parse_component(id, "PID_"), Some(0xC52B));
    }
}
