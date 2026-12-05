use super::*;
use crate::sys::ffi::cpu::{ProcessorArchitecture, system_info};
use crate::sys::ffi::system::{
    boot_time as ffi_boot_time, dns_hostname, get_reg_string_value, get_reg_value_u32,
    uptime_seconds,
};

impl SystemInner {
    fn is_windows_eleven() -> bool {
        WINDOWS_ELEVEN_BUILD_NUMBER
            <= Self::kernel_version()
                .unwrap_or_default()
                .parse()
                .unwrap_or(0)
    }
}

impl SystemInner {
    pub(crate) fn uptime() -> Result<u64, Error> {
        Ok(uptime_seconds())
    }

    pub(crate) fn boot_time() -> Result<u64, Error> {
        ffi_boot_time()
    }

    pub(crate) fn load_average() -> Result<LoadAvg, Error> {
        get_load_average()
    }

    pub(crate) fn name() -> Result<String, Error> {
        Ok("Windows".to_owned())
    }

    pub(crate) fn long_os_version() -> Result<String, Error> {
        if Self::is_windows_eleven() {
            return match get_reg_string_value(
                r"SOFTWARE\Microsoft\Windows NT\CurrentVersion",
                "ProductName",
            ) {
                Some(product_name) => Ok(product_name.replace("Windows 10 ", "Windows 11 ")),
                None => Err(Error::Other("failed to retrieve long OS version".into())),
            };
        }
        match get_reg_string_value(
            r"SOFTWARE\Microsoft\Windows NT\CurrentVersion",
            "ProductName",
        ) {
            Some(info) => Ok(info),
            None => Err(Error::Other("failed to retrieve long OS version".into())),
        }
    }

    pub(crate) fn host_name() -> Result<String, Error> {
        dns_hostname().ok_or_else(|| Error::Other("failed to retrieve host name".into()))
    }

    pub(crate) fn kernel_version() -> Result<String, Error> {
        match get_reg_string_value(
            r"SOFTWARE\Microsoft\Windows NT\CurrentVersion",
            "CurrentBuildNumber",
        ) {
            Some(info) => Ok(info),
            None => Err(Error::Other("failed to retrieve kernel version".into())),
        }
    }

    pub(crate) fn os_version() -> Result<String, Error> {
        let build_number = get_reg_string_value(
            r"SOFTWARE\Microsoft\Windows NT\CurrentVersion",
            "CurrentBuildNumber",
        )
        .unwrap_or_default();
        let major = if Self::is_windows_eleven() {
            11u32
        } else {
            u32::from_le_bytes(
                get_reg_value_u32(
                    r"SOFTWARE\Microsoft\Windows NT\CurrentVersion",
                    "CurrentMajorVersionNumber",
                )
                .unwrap_or_default(),
            )
        };
        Ok(format!("{major} ({build_number})"))
    }

    pub(crate) fn distribution_id() -> String {
        std::env::consts::OS.to_owned()
    }

    pub(crate) fn distribution_id_like() -> Vec<String> {
        Vec::new()
    }

    pub(crate) fn kernel_name() -> Option<&'static str> {
        Some("Windows")
    }

    pub(crate) fn cpu_arch() -> Option<String> {
        let info = system_info();
        let arch = match info.architecture {
            ProcessorArchitecture::Alpha => "alpha",
            ProcessorArchitecture::Alpha64 => "alpha64",
            ProcessorArchitecture::Amd64 => "x86_64",
            ProcessorArchitecture::Arm => "arm",
            ProcessorArchitecture::Arm32OnWin64 => "arm",
            ProcessorArchitecture::Arm64 => "arm64",
            ProcessorArchitecture::Ia32OnArm64 | ProcessorArchitecture::Ia32OnWin64 => "ia32",
            ProcessorArchitecture::Ia64 => "ia64",
            ProcessorArchitecture::Intel => "x86",
            ProcessorArchitecture::Mips => "mips",
            ProcessorArchitecture::Ppc => "powerpc",
            ProcessorArchitecture::Other => return None,
        };
        Some(arch.to_string())
    }

    pub(crate) fn physical_core_count() -> Result<usize, Error> {
        get_physical_core_count()
    }
}
