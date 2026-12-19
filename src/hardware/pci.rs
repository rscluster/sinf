/// A PCI device.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, PartialEq)]
pub struct PciDevice {
    /// PCI address.
    pub address: String,
    /// Vendor ID.
    pub vendor_id: u16,
    /// Device ID.
    pub device_id: u16,
    /// Class code.
    pub class: u32,
    /// Subsystem vendor ID.
    pub subsystem_vendor_id: u16,
    /// Subsystem device ID.
    pub subsystem_device_id: u16,
    /// Revision.
    pub revision: u8,
    /// Bound driver.
    pub driver: Option<String>,
    /// Current PCIe link speed in GT/s, parsed from sysfs
    /// (`current_link_speed`, e.g. `"8.0 GT/s PCIe"` -> `8.0`).
    pub current_link_speed_gtps: Option<f32>,
    /// Current PCIe link width (number of lanes).
    pub current_link_width: Option<u8>,
    /// Maximum PCIe link speed in GT/s, parsed from sysfs (`max_link_speed`).
    pub max_link_speed_gtps: Option<f32>,
    /// Maximum PCIe link width (number of lanes).
    pub max_link_width: Option<u8>,
    /// NUMA node index, or `None` when unavailable or `-1` in sysfs.
    pub numa_node: Option<i32>,
    /// IOMMU group number, taken from the `iommu_group` sysfs link name.
    pub iommu_group: Option<u32>,
}
