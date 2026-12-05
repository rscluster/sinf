use std::ffi::CStr;

use super::*;

impl SystemInner {
    pub(crate) fn uptime() -> Result<u64, Error> {
        let now = ffi::system::now_seconds();
        Ok(now.saturating_sub(Self::boot_time()? as i64) as u64)
    }

    pub(crate) fn load_average() -> Result<LoadAvg, Error> {
        let loads = ffi::system::load_average().ok_or_else(|| Error::from("getloadavg failed"))?;
        Ok(LoadAvg {
            one: loads[0],
            five: loads[1],
            fifteen: loads[2],
        })
    }

    pub(crate) fn boot_time() -> Result<u64, Error> {
        boot_time()
    }

    pub(crate) fn name() -> Result<String, Error> {
        match get_system_info(libc::KERN_OSTYPE) {
            Some(v) => Ok(v),
            None => Ok("Darwin".to_owned()),
        }
    }

    pub(crate) fn long_os_version() -> Result<String, Error> {
        #[cfg(target_os = "macos")]
        {
            let Ok(os_version) = Self::os_version() else {
                return Ok("macOS".to_owned());
            };
            // https://en.wikipedia.org/wiki/MacOS_version_history
            for (version_prefix, macos_spelling, friendly_name) in [
                ("26", "macOS", "Tahoe"),
                ("15", "macOS", "Sequoia"),
                ("14", "macOS", "Sonoma"),
                ("13", "macOS", "Ventura"),
                ("12", "macOS", "Monterey"),
                ("11", "macOS", "Big Sur"),
                // Big Sur identifies itself as 10.16 in some situations.
                ("10.16", "macOS", "Big Sur"),
                ("10.15", "macOS", "Catalina"),
                ("10.14", "macOS", "Mojave"),
                ("10.13", "macOS", "High Sierra"),
                ("10.12", "macOS", "Sierra"),
                ("10.11", "OS X", "El Capitan"),
                ("10.10", "OS X", "Yosemite"),
                ("10.9", "OS X", "Mavericks"),
                ("10.8", "OS X", "Mountain Lion"),
                ("10.7", "Mac OS X", "Lion"),
                ("10.6", "Mac OS X", "Snow Leopard"),
                ("10.5", "Mac OS X", "Leopard"),
                ("10.4", "Mac OS X", "Tiger"),
                ("10.3", "Mac OS X", "Panther"),
                ("10.2", "Mac OS X", "Jaguar"),
                ("10.1", "Mac OS X", "Puma"),
                ("10.0", "Mac OS X", "Cheetah"),
            ] {
                if os_version.starts_with(version_prefix) {
                    return Ok(format!("{macos_spelling} {os_version} {friendly_name}"));
                }
            }
            Ok(format!("macOS {os_version}"))
        }

        #[cfg(target_os = "ios")]
        {
            let mut long_name = "iOS".to_owned();
            if let Ok(os_version) = Self::os_version() {
                long_name.push(' ');
                long_name.push_str(&os_version);
            }
            Ok(long_name)
        }
    }

    pub(crate) fn host_name() -> Result<String, Error> {
        get_system_info(libc::KERN_HOSTNAME)
            .ok_or_else(|| Error::Other("failed to retrieve host name".into()))
    }

    pub(crate) fn kernel_version() -> Result<String, Error> {
        get_system_info(libc::KERN_OSRELEASE)
            .ok_or_else(|| Error::Other("failed to retrieve kernel version".into()))
    }

    pub(crate) fn os_version() -> Result<String, Error> {
        let mut buf = ffi::system::sysctl_bytes_by_name(b"kern.osproductversion\0")
            .ok_or_else(|| Error::Other("failed to retrieve OS version".into()))?;
        if let Some(pos) = buf.iter().position(|x| *x == 0) {
            buf.truncate(pos);
        }
        String::from_utf8(buf).map_err(|_| Error::Other("failed to retrieve OS version".into()))
    }

    pub(crate) fn distribution_id() -> String {
        std::env::consts::OS.to_owned()
    }

    pub(crate) fn distribution_id_like() -> Vec<String> {
        Vec::new()
    }

    pub(crate) fn kernel_name() -> Option<&'static str> {
        Some("Darwin")
    }

    pub(crate) fn cpu_arch() -> Option<String> {
        let mut mib = [libc::CTL_HW as _, libc::HW_MACHINE as _];
        let arch = ffi::system::sysctl_mib_bytes(&mut mib)?;
        CStr::from_bytes_until_nul(&arch)
            .ok()
            .and_then(|res| res.to_str().ok())
            .map(str::to_owned)
    }

    pub(crate) fn physical_core_count() -> Result<usize, Error> {
        ffi::system::sysctl_u32(b"hw.physicalcpu\0")
            .map(|count| count as usize)
            .ok_or_else(|| Error::Other("failed to retrieve physical core count".into()))
    }

    // Comment in the XNU source: https://github.com/apple-oss-distributions/xnu/blob/main/bsd/kern/kern_resource.c#L1643
    pub(crate) fn open_files_limit() -> Result<usize, Error> {
        let rlim_cur = ffi::system::rlimit_nofile()
            .ok_or_else(|| Error::Other("failed to retrieve open files limit".into()))?;
        let maxfilesperproc = ffi::system::sysctl_i32(b"kern.maxfilesperproc\0")
            .ok_or_else(|| Error::Other("failed to retrieve open files limit".into()))?;

        if maxfilesperproc >= 0 {
            Ok(std::cmp::min(rlim_cur as usize, maxfilesperproc as usize))
        } else {
            Err(Error::Other("failed to retrieve open files limit".into()))
        }
    }
}
