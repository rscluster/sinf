use super::System;

/// Best-effort virtualization and container detection.
///
/// On Linux and Android this is inferred from DMI strings and container
/// markers/cgroup paths without running external commands or contacting
/// daemons or sockets. Other platforms return the default value with both
/// fields set to `None`.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VirtualizationInfo {
    /// Detected hypervisor, for example `QEMU/KVM` or `VMware`.
    pub hypervisor: Option<String>,
    /// Detected container runtime, for example `Docker` or `Podman`.
    pub container: Option<String>,
}

impl System {
    /// Detects the hypervisor and container runtime of the current system.
    ///
    /// This is a best-effort, conservative detection based on Linux/Android
    /// system evidence (DMI strings and container markers or cgroup paths).
    /// It never executes external commands or queries daemons or sockets.
    /// Unsupported platforms return a default value with `None` fields.
    pub fn virtualization() -> VirtualizationInfo {
        cfg_select! {
            any(target_os = "linux", target_os = "android") => {
                crate::sys::system::virtualization()
            }
            _ => VirtualizationInfo::default(),
        }
    }
}
