use super::System;

/// Best-effort virtualization and container detection.
///
/// On Linux and Android this is inferred from DMI strings and container
/// markers/cgroup paths without running external commands or contacting
/// daemons or sockets. On Windows hypervisor detection uses firmware strings
/// from SMBIOS and the registry plus the CPUID hypervisor signature, and
/// container detection uses well-known environment markers. On macOS hypervisor
/// detection uses `sysctl kern.hv_vmm_present` and reports a generic
/// `Virtual machine` name when present; container detection is not applicable.
/// Other platforms return the default value with both fields set to `None`.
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
    /// This is a best-effort, conservative detection based on local system
    /// evidence: DMI strings and container markers or cgroup paths on
    /// Linux/Android; firmware strings, the CPUID hypervisor signature and
    /// well-known environment markers on Windows; `kern.hv_vmm_present` on
    /// macOS. It never executes external commands or queries daemons or
    /// sockets. Unsupported platforms return a default value with `None`
    /// fields.
    pub fn virtualization() -> VirtualizationInfo {
        cfg_select! {
            any(target_os = "linux", target_os = "android", target_os = "macos", windows) => {
                crate::sys::system::virtualization()
            }
            _ => VirtualizationInfo::default(),
        }
    }
}
