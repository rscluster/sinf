use super::{Cpu, System};

/// Detailed CPU information.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CpuDetails {
    /// CPU feature flags reported by the kernel.
    pub flags: Vec<String>,
    /// Physical sockets and their cores.
    pub sockets: Vec<CpuSocket>,
    /// CPU caches.
    pub caches: Vec<CpuCache>,
    /// Per-CPU details.
    pub per_cpu: Vec<CpuState>,
    /// Maximum CPU temperature in Celsius.
    pub temperature_celsius: Option<f32>,
    /// Total CPU package power in watts.
    pub power_watts: Option<f32>,
    /// CPU vendor identifier, for example `GenuineIntel` or `AuthenticAMD`.
    pub vendor_id: Option<String>,
    /// CPU model name reported by the platform.
    pub model_name: Option<String>,
    /// CPU family identifier.
    pub family: Option<u32>,
    /// CPU model identifier.
    pub model: Option<u32>,
    /// CPU stepping identifier.
    pub stepping: Option<u32>,
    /// CPU microcode revision, when exposed by the kernel.
    pub microcode: Option<String>,
}

impl CpuDetails {
    #[allow(dead_code)]
    pub(crate) fn from_cpus(cpus: &[Cpu]) -> Self {
        Self {
            per_cpu: cpus
                .iter()
                .enumerate()
                .map(|(index, cpu)| CpuState {
                    cpu_index: index,
                    governor: None,
                    min_frequency_mhz: None,
                    max_frequency_mhz: Some(cpu.frequency()),
                    temperature_celsius: None,
                    power_watts: None,
                })
                .collect(),
            ..Self::default()
        }
    }
}

/// A physical CPU socket.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CpuSocket {
    /// Socket identifier.
    pub id: u32,
    /// Cores in this socket.
    pub cores: Vec<CpuCore>,
}

/// A physical CPU core.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CpuCore {
    /// Core identifier inside the socket.
    pub id: u32,
    /// Logical CPUs belonging to this core.
    pub cpus: Vec<usize>,
}

/// A CPU cache level.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CpuCache {
    /// Cache level.
    pub level: u8,
    /// Cache kind, for example `Data`, `Instruction` or `Unified`.
    pub kind: String,
    /// Cache size in bytes.
    pub size_bytes: u64,
    /// Logical CPUs sharing this cache.
    pub shared_cpus: Vec<usize>,
}

/// Runtime details for one logical CPU.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CpuState {
    /// Logical CPU index.
    pub cpu_index: usize,
    /// Current frequency governor.
    pub governor: Option<String>,
    /// Minimum frequency in MHz.
    pub min_frequency_mhz: Option<u64>,
    /// Maximum frequency in MHz.
    pub max_frequency_mhz: Option<u64>,
    /// Temperature in Celsius.
    pub temperature_celsius: Option<f32>,
    /// Power in watts.
    pub power_watts: Option<f32>,
}

impl System {
    /// Returns detailed CPU information.
    ///
    /// Fields that are not exposed by the platform are empty or `None`.
    /// Windows fills CPUID flags, topology, caches, frequency, vendor/model
    /// identification, family/model/stepping, the microcode revision from the
    /// processor registry key, the active power-scheme name as `governor`, and
    /// the ACPI thermal-zone temperature when available. macOS fills vendor and
    /// model identity from sysctl plus family/model/stepping/microcode when the
    /// kernel exposes them (Intel Macs). Per-CPU temperature and package power
    /// stay `None` where unsupported.
    pub fn cpu_details(&self) -> CpuDetails {
        cfg_select! {
            any(target_os = "linux", target_os = "android") => {
                crate::sys::system::cpu_details(self.inner.cpus())
            }
            any(target_os = "macos", windows) => {
                crate::sys::system::cpu_details(self.inner.cpus())
            }
            _ => CpuDetails::from_cpus(self.inner.cpus()),
        }
    }
}
