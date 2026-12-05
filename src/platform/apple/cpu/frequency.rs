use crate::sys::ffi::system::sysctl_u64;

#[allow(unused_variables)]
pub(crate) fn get_cpu_frequency(brand: &str) -> u64 {
    if let Some(frequency) = sysctl_u64(b"hw.cpufrequency\0") {
        return frequency / 1_000_000;
    }

    #[cfg(any(target_os = "ios", feature = "apple-sandbox"))]
    {
        0
    }
    #[cfg(not(any(target_os = "ios", feature = "apple-sandbox")))]
    {
        crate::sys::inner::cpu::get_cpu_frequency(brand)
    }
}
