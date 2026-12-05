use std::fs;
use std::path::Path;

use crate::hardware::{NetworkBusType, NetworkDevice, UsbNetworkInfo};

use super::helpers::{read_hex_u16, read_link_name, read_trim, read_u8};

pub(super) fn load() -> Vec<NetworkDevice> {
    load_from(Path::new("/sys"))
}

fn load_from(root: &Path) -> Vec<NetworkDevice> {
    let Ok(entries) = fs::read_dir(root.join("class/net")) else {
        return Vec::new();
    };
    let mut devices: Vec<NetworkDevice> = entries
        .flatten()
        .filter_map(|entry| {
            let path = entry.path();
            let name = path.file_name()?.to_string_lossy().into_owned();
            let device = path.join("device");
            let available = device.exists();
            let device_path = if available {
                fs::canonicalize(&device).ok()
            } else {
                None
            };
            let bus_type = if !available {
                NetworkBusType::Virtual
            } else if let Some(path) = device_path.as_deref() {
                bus_type(path)
            } else {
                NetworkBusType::Other
            };
            let pci_address = if bus_type == NetworkBusType::Pci {
                device_path
                    .as_deref()
                    .and_then(|path| path.file_name())
                    .map(|name| name.to_string_lossy().into_owned())
            } else {
                None
            };
            let usb = if bus_type == NetworkBusType::Usb {
                device_path.as_deref().and_then(usb_info)
            } else {
                None
            };
            Some(NetworkDevice {
                name,
                driver: read_link_name(&device.join("driver")),
                pci_address,
                virtual_device: bus_type == NetworkBusType::Virtual,
                bus_type,
                usb,
                is_wireless: path.join("wireless").exists(),
            })
        })
        .collect();
    devices.sort_by(|a, b| a.name.cmp(&b.name));
    devices
}

fn bus_type(device: &Path) -> NetworkBusType {
    let name = fs::canonicalize(device.join("subsystem"))
        .ok()
        .and_then(|path| {
            path.file_name()
                .map(|name| name.to_string_lossy().into_owned())
        });
    match name.as_deref() {
        Some("pci") => NetworkBusType::Pci,
        Some("usb") => NetworkBusType::Usb,
        Some("platform") => NetworkBusType::Platform,
        _ => NetworkBusType::Other,
    }
}

fn usb_info(device: &Path) -> Option<UsbNetworkInfo> {
    let mut current = Some(device);
    while let Some(path) = current {
        if path.join("idVendor").exists()
            && path.join("busnum").exists()
            && path.join("devnum").exists()
        {
            return Some(UsbNetworkInfo {
                bus: read_u8(&path.join("busnum"))?,
                device: read_u8(&path.join("devnum"))?,
                vendor_id: read_hex_u16(&path.join("idVendor"))?,
                product_id: read_hex_u16(&path.join("idProduct"))?,
                manufacturer: read_trim(&path.join("manufacturer")),
                product: read_trim(&path.join("product")),
                serial: read_trim(&path.join("serial")),
            });
        }
        current = path.parent();
    }
    None
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    use crate::hardware::NetworkBusType;

    use super::load_from;

    fn link(target: &Path, link: &Path) {
        std::os::unix::fs::symlink(target, link).unwrap();
    }

    fn write(path: &Path, value: &str) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, value).unwrap();
    }

    fn add_pci(root: &Path, name: &str, address: &str) {
        let iface = root.join("class/net").join(name);
        let device = root.join("devices/pci0000:00").join(address);
        let driver = root.join("bus/pci/drivers/e1000e");
        fs::create_dir_all(&device).unwrap();
        fs::create_dir_all(&driver).unwrap();
        fs::create_dir_all(&iface).unwrap();
        link(&root.join("bus/pci"), &device.join("subsystem"));
        link(&driver, &device.join("driver"));
        link(&device, &iface.join("device"));
    }

    fn add_usb(
        root: &Path,
        name: &str,
        device_name: &str,
        vendor: &str,
        product: &str,
        wireless: bool,
    ) {
        let iface = root.join("class/net").join(name);
        let usb_device = root.join("devices/usb1").join(device_name);
        let interface = usb_device.join(format!("{device_name}:1.0"));
        let driver = root.join("bus/usb/drivers/net_driver");
        fs::create_dir_all(&interface).unwrap();
        fs::create_dir_all(&driver).unwrap();
        fs::create_dir_all(&iface).unwrap();
        link(&root.join("bus/usb"), &interface.join("subsystem"));
        link(&driver, &interface.join("driver"));
        for (key, value) in [
            ("busnum", "1"),
            ("devnum", "2"),
            ("idVendor", vendor),
            ("idProduct", product),
            ("manufacturer", "Vendor Inc."),
            ("product", "Network Adapter"),
            ("serial", "ABC123"),
        ] {
            write(&usb_device.join(key), value);
        }
        link(&interface, &iface.join("device"));
        if wireless {
            fs::create_dir_all(iface.join("wireless")).unwrap();
        }
    }

    fn fixture() -> tempfile::TempDir {
        let root = tempfile::tempdir().unwrap();
        let path = root.path();
        add_pci(path, "eth0", "0000:00:1f.6");
        add_usb(path, "wlan0", "1-1", "0bda", "c820", true);
        add_usb(path, "enp0s20u2", "1-2", "0b95", "772b", false);
        fs::create_dir_all(path.join("class/net/docker0")).unwrap();
        let mouse = path.join("devices/usb1/1-3");
        write(&mouse.join("busnum"), "1");
        write(&mouse.join("devnum"), "4");
        write(&mouse.join("idVendor"), "046d");
        write(&mouse.join("idProduct"), "c52b");
        root
    }

    #[test]
    fn classifies_pci_interface() {
        let root = fixture();
        let devices = load_from(root.path());
        let eth0 = devices.iter().find(|d| d.name == "eth0").unwrap();
        assert_eq!(eth0.bus_type, NetworkBusType::Pci);
        assert_eq!(eth0.pci_address.as_deref(), Some("0000:00:1f.6"));
        assert_eq!(eth0.driver.as_deref(), Some("e1000e"));
        assert!(!eth0.virtual_device);
        assert!(eth0.usb.is_none());
        assert!(!eth0.is_wireless);
    }

    #[test]
    fn correlates_usb_wireless_interface() {
        let root = fixture();
        let devices = load_from(root.path());
        let wlan0 = devices.iter().find(|d| d.name == "wlan0").unwrap();
        assert_eq!(wlan0.bus_type, NetworkBusType::Usb);
        assert_eq!(wlan0.pci_address, None);
        assert!(wlan0.is_wireless);
        assert!(!wlan0.virtual_device);
        let usb = wlan0.usb.as_ref().unwrap();
        assert_eq!(usb.bus, 1);
        assert_eq!(usb.device, 2);
        assert_eq!(usb.vendor_id, 0x0bda);
        assert_eq!(usb.product_id, 0xc820);
        assert_eq!(usb.manufacturer.as_deref(), Some("Vendor Inc."));
        assert_eq!(usb.product.as_deref(), Some("Network Adapter"));
        assert_eq!(usb.serial.as_deref(), Some("ABC123"));
    }

    #[test]
    fn correlates_usb_ethernet_interface() {
        let root = fixture();
        let devices = load_from(root.path());
        let eth = devices.iter().find(|d| d.name == "enp0s20u2").unwrap();
        assert_eq!(eth.bus_type, NetworkBusType::Usb);
        assert_eq!(eth.pci_address, None);
        assert!(eth.usb.is_some());
        assert!(!eth.is_wireless);
    }

    #[test]
    fn classifies_virtual_interface() {
        let root = fixture();
        let devices = load_from(root.path());
        let docker0 = devices.iter().find(|d| d.name == "docker0").unwrap();
        assert_eq!(docker0.bus_type, NetworkBusType::Virtual);
        assert!(docker0.virtual_device);
        assert_eq!(docker0.pci_address, None);
        assert!(docker0.usb.is_none());
        assert_eq!(docker0.driver, None);
        assert!(!docker0.is_wireless);
    }

    #[test]
    fn ignores_non_network_usb_devices() {
        let root = fixture();
        let devices = load_from(root.path());
        let names: Vec<&str> = devices.iter().map(|d| d.name.as_str()).collect();
        assert_eq!(names, ["docker0", "enp0s20u2", "eth0", "wlan0"]);
    }
}
