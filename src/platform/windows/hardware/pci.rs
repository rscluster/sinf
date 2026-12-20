use crate::hardware::PciDevice;

use super::device::{DeviceEntry, present_devices};

pub(super) fn load() -> Vec<PciDevice> {
    let mut devices = present_devices()
        .iter()
        .filter_map(parse_device)
        .collect::<Vec<_>>();
    devices.sort_by(|left, right| left.address.cmp(&right.address));
    devices
}

fn parse_device(device: &DeviceEntry) -> Option<PciDevice> {
    let id = device
        .hardware_ids
        .iter()
        .find(|id| id.starts_with("PCI\\"))?;
    let vendor_id = parse_hex_component(id, "VEN_")?;
    let device_id = parse_hex_component(id, "DEV_")?;
    let subsystem = parse_subsystem(id).unwrap_or_default();
    let revision = parse_hex_component(id, "REV_").unwrap_or(0) as u8;
    let bus = device.bus_number.unwrap_or(0);
    let address = device.address.unwrap_or(0);
    let device_number = (address >> 16) & 0xFFFF;
    let function = address & 0xFFFF;

    Some(PciDevice {
        address: format!("0000:{bus:02x}:{device_number:02x}.{function:x}"),
        vendor_id,
        device_id,
        class: class_code(device.class.as_deref()),
        subsystem_vendor_id: subsystem.0,
        subsystem_device_id: subsystem.1,
        revision,
        driver: device.driver.clone(),
        current_link_speed_gtps: device.current_link_speed_gtps,
        current_link_width: device.current_link_width,
        max_link_speed_gtps: device.max_link_speed_gtps,
        max_link_width: device.max_link_width,
        numa_node: device.numa_node,
        iommu_group: None,
    })
}

fn parse_hex_component(id: &str, component: &str) -> Option<u16> {
    id.split(['\\', '&'])
        .find_map(|part| part.strip_prefix(component))
        .and_then(|value| u16::from_str_radix(value, 16).ok())
}

fn parse_subsystem(id: &str) -> Option<(u16, u16)> {
    let value = id
        .split('&')
        .find_map(|part| part.strip_prefix("SUBSYS_"))?;
    if value.len() < 8 {
        return None;
    }
    Some((
        u16::from_str_radix(&value[4..8], 16).ok()?,
        u16::from_str_radix(&value[..4], 16).ok()?,
    ))
}

fn class_code(class: Option<&str>) -> u32 {
    match class.unwrap_or_default() {
        "Display" => 0x030000,
        "Net" => 0x020000,
        "SCSIAdapter" | "HDC" | "DiskDrive" | "Volume" => 0x010000,
        "System" | "Motherboard" => 0x060000,
        "USB" => 0x0C0300,
        "Media" => 0x040000,
        "Keyboard" | "Mouse" => 0x090000,
        "SmartCardReader" => 0x0B0000,
        "Camera" => 0x0E0000,
        "SoftwareDevice" => 0xFF0000,
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::{parse_hex_component, parse_subsystem};

    #[test]
    fn parses_pci_hardware_id() {
        let id = r"PCI\VEN_8086&DEV_1234&SUBSYS_56789012&REV_0A";
        assert_eq!(parse_hex_component(id, "VEN_"), Some(0x8086));
        assert_eq!(parse_hex_component(id, "DEV_"), Some(0x1234));
        assert_eq!(parse_subsystem(id), Some((0x9012, 0x5678)));
        assert_eq!(parse_hex_component(id, "REV_"), Some(0x0A));
    }
}
