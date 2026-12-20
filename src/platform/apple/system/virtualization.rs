use crate::VirtualizationInfo;
use crate::sys::ffi;

pub(crate) fn virtualization() -> VirtualizationInfo {
    #[cfg(target_os = "macos")]
    let hypervisor = ffi::system::is_virtual_machine()
        .filter(|present| *present)
        .map(|_| "Virtual machine".to_owned());
    #[cfg(not(target_os = "macos"))]
    let hypervisor = None;

    VirtualizationInfo {
        hypervisor,
        container: None,
    }
}
