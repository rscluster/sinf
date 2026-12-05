/// Physical bus type carrying a network interface.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NetworkBusType {
    /// PCI or PCIe device.
    Pci,
    /// USB device.
    Usb,
    /// Platform device.
    Platform,
    /// Virtual interface with no physical device.
    Virtual,
    /// Any other physical bus.
    Other,
}

/// USB device details for a network interface.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UsbNetworkInfo {
    /// Bus number.
    pub bus: u8,
    /// Device address.
    pub device: u8,
    /// Vendor ID.
    pub vendor_id: u16,
    /// Product ID.
    pub product_id: u16,
    /// Manufacturer.
    pub manufacturer: Option<String>,
    /// Product name.
    pub product: Option<String>,
    /// Serial number.
    pub serial: Option<String>,
}

/// A network interface.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NetworkDevice {
    /// Interface name.
    pub name: String,
    /// Bound driver.
    pub driver: Option<String>,
    /// Parent PCI address.
    pub pci_address: Option<String>,
    /// Whether the interface is virtual.
    pub virtual_device: bool,
    /// Physical bus type.
    pub bus_type: NetworkBusType,
    /// USB device details when the interface is attached over USB.
    pub usb: Option<UsbNetworkInfo>,
    /// Whether the interface is wireless.
    pub is_wireless: bool,
}
