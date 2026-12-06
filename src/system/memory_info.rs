use super::System;

/// Detailed memory information.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, PartialEq)]
pub struct MemoryDetails {
    /// Total RAM in bytes.
    pub total: u64,
    /// Free RAM in bytes.
    pub free: u64,
    /// Available RAM in bytes.
    pub available: u64,
    /// Used RAM in bytes.
    pub used: u64,
    /// Buffers in bytes.
    pub buffers: u64,
    /// Page cache in bytes.
    pub cached: u64,
    /// Shared memory in bytes.
    pub shared: u64,
    /// Reclaimable slab memory in bytes.
    pub slab_reclaimable: u64,
    /// Total swap in bytes.
    pub swap_total: u64,
    /// Free swap in bytes.
    pub swap_free: u64,
    /// Used swap in bytes.
    pub swap_used: u64,
    /// Huge page information.
    pub huge_pages: Option<HugePages>,
    /// Pressure stall information.
    pub pressure: MemoryPressure,
    /// NUMA nodes.
    pub numa_nodes: Vec<NumaNode>,
    /// zram devices.
    pub zram_devices: Vec<ZramDevice>,
    /// Memory modules reported by EDAC, when available.
    pub modules: Vec<MemoryModule>,
}

impl MemoryDetails {
    #[allow(dead_code)]
    pub(crate) fn basic(
        total: u64,
        free: u64,
        available: u64,
        used: u64,
        swap_total: u64,
        swap_free: u64,
        swap_used: u64,
    ) -> Self {
        Self {
            total,
            free,
            available,
            used,
            buffers: 0,
            cached: 0,
            shared: 0,
            slab_reclaimable: 0,
            swap_total,
            swap_free,
            swap_used,
            huge_pages: None,
            pressure: MemoryPressure::default(),
            numa_nodes: Vec::new(),
            zram_devices: Vec::new(),
            modules: Vec::new(),
        }
    }
}

/// Pressure stall information for one resource.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Pressure {
    /// Average stall percentage over 10 seconds.
    pub avg10: f32,
    /// Average stall percentage over 60 seconds.
    pub avg60: f32,
    /// Average stall percentage over 300 seconds.
    pub avg300: f32,
    /// Total stall time in microseconds.
    pub total_micros: u64,
}

/// Pressure stall information for CPU, memory and I/O.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct MemoryPressure {
    /// CPU pressure.
    pub cpu: Option<Pressure>,
    /// Memory pressure.
    pub memory: Option<Pressure>,
    /// I/O pressure.
    pub io: Option<Pressure>,
}

/// Huge page information.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct HugePages {
    /// Total number of huge pages.
    pub total: u64,
    /// Free huge pages.
    pub free: u64,
    /// Reserved huge pages.
    pub reserved: u64,
    /// Surplus huge pages.
    pub surplus: u64,
    /// Size of one huge page in bytes.
    pub size_bytes: u64,
}

/// A NUMA node.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NumaNode {
    /// Node identifier.
    pub id: u32,
    /// Total memory in bytes.
    pub total: u64,
    /// Free memory in bytes.
    pub free: u64,
    /// Used memory in bytes.
    pub used: u64,
    /// CPUs attached to this node.
    pub cpus: Vec<usize>,
}

/// A memory module reported by EDAC.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MemoryModule {
    /// DIMM label.
    pub label: Option<String>,
    /// DIMM location.
    pub location: Option<String>,
    /// Size in bytes.
    pub size_bytes: Option<u64>,
    /// Memory controller.
    pub controller: u32,
    /// DIMM index.
    pub dimm: u32,
    /// Memory type.
    pub memory_type: Option<String>,
    /// Device type.
    pub device_type: Option<String>,
    /// EDAC mode.
    pub edac_mode: Option<String>,
    /// Corrected errors.
    pub corrected_errors: Option<u64>,
    /// Uncorrected errors.
    pub uncorrected_errors: Option<u64>,
}

/// A zram block device.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ZramDevice {
    /// Device name, for example `zram0`.
    pub name: String,
    /// Configured disk size in bytes.
    pub disksize: u64,
    /// Original data size in bytes.
    pub orig_data_size: u64,
    /// Compressed data size in bytes.
    pub compr_data_size: u64,
    /// Memory used by the device in bytes.
    pub mem_used_total: u64,
    /// Compression algorithm.
    pub algorithm: Option<String>,
}

impl System {
    /// Returns detailed memory information.
    ///
    /// Fields that are not exposed by the platform are zero or empty. Windows
    /// fills the basic totals and the system cache; PSI, NUMA, zram, EDAC and
    /// huge-page counters are not exposed by the standard Win32 API.
    pub fn memory_details(&self) -> MemoryDetails {
        cfg_select! {
            any(target_os = "linux", target_os = "android") => {
                crate::sys::system::memory_details()
            }
            windows => crate::sys::system::memory_details(&self.inner),
            _ => MemoryDetails::basic(
                self.inner.total_memory(),
                self.inner.free_memory(),
                self.inner.available_memory(),
                self.inner.used_memory(),
                self.inner.total_swap(),
                self.inner.free_swap(),
                self.inner.used_swap(),
            ),
        }
    }
}
