use std::fs;
use std::path::Path;

use crate::hardware::PciDevice;

use super::helpers::{read_hex_u8, read_hex_u16, read_hex_u32, read_link_name, read_trim, read_u8};

pub(super) fn load() -> Vec<PciDevice> {
    load_from(Path::new("/sys/bus/pci/devices"))
}

fn load_from(root: &Path) -> Vec<PciDevice> {
    let Ok(entries) = fs::read_dir(root) else {
        return Vec::new();
    };
    let mut devices: Vec<PciDevice> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter_map(|path| {
            let address = path.file_name()?.to_string_lossy().into_owned();
            let vendor_id = read_hex_u16(&path.join("vendor"))?;
            let device_id = read_hex_u16(&path.join("device"))?;
            Some(PciDevice {
                address,
                vendor_id,
                device_id,
                class: read_hex_u32(&path.join("class")).unwrap_or(0),
                subsystem_vendor_id: read_hex_u16(&path.join("subsystem_vendor")).unwrap_or(0),
                subsystem_device_id: read_hex_u16(&path.join("subsystem_device")).unwrap_or(0),
                revision: read_hex_u8(&path.join("revision")).unwrap_or(0),
                driver: read_link_name(&path.join("driver")),
                current_link_speed_gtps: read_gtps(&path.join("current_link_speed")),
                current_link_width: read_u8(&path.join("current_link_width")),
                max_link_speed_gtps: read_gtps(&path.join("max_link_speed")),
                max_link_width: read_u8(&path.join("max_link_width")),
                numa_node: read_numa_node(&path.join("numa_node")),
                iommu_group: read_iommu_group(&path.join("iommu_group")),
            })
        })
        .collect();
    devices.sort_by(|a, b| a.address.cmp(&b.address));
    devices
}

fn read_gtps(path: &Path) -> Option<f32> {
    parse_gtps(&read_trim(path)?)
}

fn parse_gtps(value: &str) -> Option<f32> {
    let token = value.split_whitespace().next()?;
    token
        .parse::<f32>()
        .ok()
        .filter(|speed| speed.is_finite() && *speed > 0.0)
}

fn read_numa_node(path: &Path) -> Option<i32> {
    read_trim(path)?
        .parse::<i32>()
        .ok()
        .filter(|node| *node >= 0)
}

fn read_iommu_group(path: &Path) -> Option<u32> {
    if let Some(target) = read_link_name(path)
        && let Ok(group) = target.parse::<u32>()
    {
        return Some(group);
    }
    read_trim(path)?.parse().ok()
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::os::unix::fs::symlink;

    #[test]
    fn parses_pci_entries_and_skips_malformed() {
        let root = tempfile::tempdir().unwrap();
        let device = root.path().join("0000:00:01.0");
        fs::create_dir(&device).unwrap();
        for (name, value) in [
            ("vendor", "0x1022"),
            ("device", "0x14b5"),
            ("class", "0x060000"),
            ("subsystem_vendor", "0x1043"),
            ("subsystem_device", "0x1234"),
            ("revision", "0x01"),
        ] {
            fs::write(device.join(name), value).unwrap();
        }
        fs::create_dir(root.path().join("malformed")).unwrap();

        let devices = super::load_from(root.path());
        assert_eq!(devices.len(), 1);
        let device = &devices[0];
        assert_eq!(device.address, "0000:00:01.0");
        assert_eq!(device.vendor_id, 0x1022);
        assert_eq!(device.device_id, 0x14b5);
        assert_eq!(device.class, 0x060000);
        assert_eq!(device.revision, 1);
        assert_eq!(device.current_link_speed_gtps, None);
        assert_eq!(device.current_link_width, None);
        assert_eq!(device.max_link_speed_gtps, None);
        assert_eq!(device.max_link_width, None);
        assert_eq!(device.numa_node, None);
        assert_eq!(device.iommu_group, None);
    }

    #[test]
    fn parses_link_attributes_numa_and_iommu_group() {
        let root = tempfile::tempdir().unwrap();
        let device = root.path().join("0000:00:01.0");
        fs::create_dir(&device).unwrap();
        for (name, value) in [
            ("vendor", "0x8086"),
            ("device", "0x1234"),
            ("current_link_speed", "8.0 GT/s PCIe"),
            ("current_link_width", "16"),
            ("max_link_speed", "16.0 GT/s PCIe"),
            ("max_link_width", "16"),
            ("numa_node", "0"),
        ] {
            fs::write(device.join(name), value).unwrap();
        }
        symlink(
            "../../../kernel/iommu_groups/42",
            device.join("iommu_group"),
        )
        .unwrap();

        let devices = super::load_from(root.path());
        assert_eq!(devices.len(), 1);
        let device = &devices[0];
        assert_eq!(device.current_link_speed_gtps, Some(8.0));
        assert_eq!(device.current_link_width, Some(16));
        assert_eq!(device.max_link_speed_gtps, Some(16.0));
        assert_eq!(device.max_link_width, Some(16));
        assert_eq!(device.numa_node, Some(0));
        assert_eq!(device.iommu_group, Some(42));
    }

    #[test]
    fn ignores_invalid_link_attributes() {
        let root = tempfile::tempdir().unwrap();
        let device = root.path().join("0000:00:02.0");
        fs::create_dir(&device).unwrap();
        for (name, value) in [
            ("vendor", "0x8086"),
            ("device", "0x5678"),
            ("current_link_speed", "Unknown"),
            ("current_link_width", "wide"),
            ("max_link_speed", ""),
            ("max_link_width", "x16"),
            ("numa_node", "-1"),
        ] {
            fs::write(device.join(name), value).unwrap();
        }

        let devices = super::load_from(root.path());
        assert_eq!(devices.len(), 1);
        let device = &devices[0];
        assert_eq!(device.current_link_speed_gtps, None);
        assert_eq!(device.current_link_width, None);
        assert_eq!(device.max_link_speed_gtps, None);
        assert_eq!(device.max_link_width, None);
        assert_eq!(device.numa_node, None);
        assert_eq!(device.iommu_group, None);
    }

    #[test]
    fn parses_gtps_values() {
        assert_eq!(super::parse_gtps("2.5 GT/s PCIe"), Some(2.5));
        assert_eq!(super::parse_gtps("32.0 GT/s"), Some(32.0));
        assert_eq!(super::parse_gtps("Unknown"), None);
        assert_eq!(super::parse_gtps(""), None);
    }
}
