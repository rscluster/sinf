use std::mem::{size_of, zeroed};
use std::os::windows::ffi::OsStrExt;
use std::time::SystemTime;

use windows::Win32::Foundation::ERROR_MORE_DATA;
use windows::Win32::System::ProcessStatus::{K32GetPerformanceInfo, PERFORMANCE_INFORMATION};
use windows::Win32::System::Registry::{
    HKEY, HKEY_LOCAL_MACHINE, KEY_READ, REG_NONE, RegCloseKey, RegOpenKeyExW, RegQueryValueExW,
};
use windows::Win32::System::SystemInformation::{
    ComputerNamePhysicalDnsHostname, GetComputerNameExW, GetTickCount64, GlobalMemoryStatusEx,
    MEMORYSTATUSEX,
};
use windows::core::{PCWSTR, PWSTR};

use crate::Error;

pub(crate) struct MemoryStatus {
    pub(crate) total_phys: u64,
    pub(crate) avail_phys: u64,
}

pub(crate) struct PerformanceInfo {
    pub(crate) page_size: u64,
    pub(crate) physical_total: u64,
    pub(crate) commit_limit: u64,
    pub(crate) commit_total: u64,
    pub(crate) system_cache: u64,
}

pub(crate) fn uptime_seconds() -> u64 {
    unsafe { GetTickCount64() / 1_000 }
}

pub(crate) fn boot_time() -> Result<u64, Error> {
    let n = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_err(|err| Error::Other(Box::new(err)))?;
    let system_time_ns = n.as_nanos();
    let tick_count_ns = unsafe { GetTickCount64() } as u128 * 1_000_000;
    let boot_time_sec = system_time_ns.saturating_sub(tick_count_ns) / 1_000_000_000;
    Ok(boot_time_sec.try_into().unwrap_or(u64::MAX))
}

pub(crate) fn dns_hostname() -> Option<String> {
    let mut buffer_size = 0;
    unsafe {
        let _err = GetComputerNameExW(ComputerNamePhysicalDnsHostname, None, &mut buffer_size);

        let mut buffer = vec![0_u16; buffer_size as usize];

        if GetComputerNameExW(
            ComputerNamePhysicalDnsHostname,
            Some(PWSTR::from_raw(buffer.as_mut_ptr())),
            &mut buffer_size,
        )
        .is_ok()
        {
            if let Some(pos) = buffer.iter().position(|c| *c == 0) {
                buffer.truncate(pos);
            }

            if let Ok(info) = String::from_utf16(&buffer) {
                return Some(info);
            }
        }
    }

    sinf_debug!("Failed to get computer hostname");
    None
}

pub(crate) fn memory_status() -> Option<MemoryStatus> {
    let mut mem_info: MEMORYSTATUSEX = unsafe { zeroed() };
    mem_info.dwLength = size_of::<MEMORYSTATUSEX>() as _;
    let _err = unsafe { GlobalMemoryStatusEx(&mut mem_info) };
    Some(MemoryStatus {
        total_phys: mem_info.ullTotalPhys as _,
        avail_phys: mem_info.ullAvailPhys as _,
    })
}

pub(crate) fn performance_info() -> Option<PerformanceInfo> {
    let mut perf_info: PERFORMANCE_INFORMATION = unsafe { zeroed() };
    if unsafe { K32GetPerformanceInfo(&mut perf_info, size_of::<PERFORMANCE_INFORMATION>() as _) }
        .as_bool()
    {
        Some(PerformanceInfo {
            page_size: perf_info.PageSize as u64,
            physical_total: perf_info.PhysicalTotal as u64,
            commit_limit: perf_info.CommitLimit as u64,
            commit_total: perf_info.CommitTotal as u64,
            system_cache: perf_info.SystemCache as u64,
        })
    } else {
        None
    }
}

fn utf16_str<S: AsRef<std::ffi::OsStr> + ?Sized>(text: &S) -> Vec<u16> {
    std::ffi::OsStr::new(text)
        .encode_wide()
        .chain(Some(0))
        .collect::<Vec<_>>()
}

struct RegKey(HKEY);

impl RegKey {
    unsafe fn open(hkey: HKEY, path: &[u16]) -> Option<Self> {
        let mut new_hkey = Default::default();
        if unsafe {
            RegOpenKeyExW(
                hkey,
                PCWSTR::from_raw(path.as_ptr()),
                Some(0),
                KEY_READ,
                &mut new_hkey,
            )
        }
        .is_err()
        {
            return None;
        }
        Some(Self(new_hkey))
    }

    unsafe fn get_value(
        &self,
        field_name: &[u16],
        buf: &mut [u8],
        buf_len: &mut u32,
    ) -> windows::core::Result<()> {
        let mut buf_type = REG_NONE;

        unsafe {
            RegQueryValueExW(
                self.0,
                PCWSTR::from_raw(field_name.as_ptr()),
                None,
                Some(&mut buf_type),
                Some(buf.as_mut_ptr()),
                Some(buf_len),
            )
        }
        .ok()
    }
}

impl Drop for RegKey {
    fn drop(&mut self) {
        let _err = unsafe { RegCloseKey(self.0) };
    }
}

pub(crate) fn get_reg_string_value(path: &str, field_name: &str) -> Option<String> {
    let c_path = utf16_str(path);
    let c_field_name = utf16_str(field_name);

    unsafe {
        let new_key = RegKey::open(HKEY_LOCAL_MACHINE, &c_path)?;
        let mut buf_len: u32 = 2048;
        let mut buf: Vec<u8> = Vec::with_capacity(buf_len as usize);

        loop {
            match new_key.get_value(&c_field_name, &mut buf, &mut buf_len) {
                Ok(()) => break,
                Err(err) if err.code() == ERROR_MORE_DATA.to_hresult() => {
                    // Needs to be updated for `Vec::reserve` to actually add additional capacity.
                    buf.set_len(buf.capacity());
                    buf.reserve(buf_len as _);
                }
                _ => return None,
            }
        }

        buf.set_len(buf_len as _);

        let words = std::slice::from_raw_parts(buf.as_ptr() as *const u16, buf.len() / 2);
        let mut s = String::from_utf16_lossy(words);
        while s.ends_with('\u{0}') {
            s.pop();
        }
        Some(s)
    }
}

pub(crate) fn get_reg_value_u32(path: &str, field_name: &str) -> Option<[u8; 4]> {
    let c_path = utf16_str(path);
    let c_field_name = utf16_str(field_name);

    unsafe {
        let new_key = RegKey::open(HKEY_LOCAL_MACHINE, &c_path)?;
        let mut buf_len: u32 = 4;
        let mut buf = [0u8; 4];

        new_key
            .get_value(&c_field_name, &mut buf, &mut buf_len)
            .map(|_| buf)
            .ok()
    }
}

pub(crate) fn get_reg_binary_value(path: &str, field_name: &str) -> Option<Vec<u8>> {
    let c_path = utf16_str(path);
    let c_field_name = utf16_str(field_name);

    unsafe {
        let new_key = RegKey::open(HKEY_LOCAL_MACHINE, &c_path)?;
        let mut buf_type = REG_NONE;
        let mut buf_len = 0u32;
        let _ = RegQueryValueExW(
            new_key.0,
            PCWSTR::from_raw(c_field_name.as_ptr()),
            None,
            Some(&mut buf_type),
            None,
            Some(&mut buf_len),
        );
        if buf_len == 0 || buf_len > 1024 {
            return None;
        }

        let mut buf = vec![0u8; buf_len as usize];
        let mut read_len = buf_len;
        new_key
            .get_value(&c_field_name, &mut buf, &mut read_len)
            .ok()?;
        buf.truncate(read_len as usize);
        Some(buf)
    }
}
