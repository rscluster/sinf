use crate::sys::ffi;
use crate::{Cpu, CpuDetails};

pub(crate) fn cpu_details(cpus: &[Cpu]) -> CpuDetails {
    let mut details = CpuDetails::from_cpus(cpus);

    if let Some(cpu) = cpus.first() {
        let vendor = cpu.vendor_id().trim();
        if !vendor.is_empty() {
            details.vendor_id = Some(vendor.to_owned());
        }
        let brand = cpu.brand().trim();
        if !brand.is_empty() {
            details.model_name = Some(brand.to_owned());
        }
    }

    details.family = ffi::system::sysctl_u32(b"machdep.cpu.family\0");
    details.model = ffi::system::sysctl_u32(b"machdep.cpu.model\0");
    details.stepping = ffi::system::sysctl_u32(b"machdep.cpu.stepping\0");
    details.microcode = ffi::system::sysctl_u32(b"machdep.cpu.microcode_version\0")
        .map(|value| format!("0x{value:x}"));

    details
}
