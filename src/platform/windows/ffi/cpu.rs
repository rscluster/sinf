#[cfg(feature = "gpu")]
use std::collections::HashMap;
use std::io::Error;
use std::mem;

use windows::Win32::Foundation::ERROR_INSUFFICIENT_BUFFER;
#[cfg(feature = "gpu")]
use windows::Win32::Foundation::{CloseHandle, ERROR_SUCCESS, HANDLE};
#[cfg(feature = "gpu")]
use windows::Win32::System::Performance::{
    PDH_FMT_COUNTERVALUE, PDH_FMT_DOUBLE, PDH_HCOUNTER, PDH_HQUERY, PERF_DETAIL_NOVICE,
    PdhAddEnglishCounterW, PdhCloseQuery, PdhCollectQueryData, PdhEnumObjectsW,
    PdhGetFormattedCounterValue, PdhOpenQueryW, PdhRemoveCounter,
};
use windows::Win32::System::Power::{
    CallNtPowerInformation, PROCESSOR_POWER_INFORMATION, ProcessorInformation,
};
use windows::Win32::System::SystemInformation::{
    GetLogicalProcessorInformationEx, GetSystemInfo, RelationAll, RelationProcessorCore,
    SYSTEM_INFO, SYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX,
};
#[cfg(feature = "gpu")]
use windows::core::PCWSTR;

#[cfg(all(not(target_arch = "x86_64"), not(target_arch = "x86")))]
use super::system::get_reg_string_value;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct ProcessorCoreInfo {
    pub(crate) cpus: Vec<usize>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct ProcessorPackageInfo {
    pub(crate) cpus: Vec<usize>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct ProcessorCacheInfo {
    pub(crate) level: u8,
    pub(crate) kind: String,
    pub(crate) size_bytes: u64,
    pub(crate) shared_cpus: Vec<usize>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct ProcessorFrequency {
    pub(crate) current_mhz: u64,
    pub(crate) max_mhz: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ProcessorArchitecture {
    Alpha,
    Alpha64,
    Amd64,
    Arm,
    Arm32OnWin64,
    Arm64,
    Ia32OnArm64,
    Ia32OnWin64,
    Ia64,
    Intel,
    Mips,
    Ppc,
    Other,
}

pub(crate) struct SystemInfo {
    pub(crate) architecture: ProcessorArchitecture,
    pub(crate) num_processors: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct CpuidIdentity {
    pub(crate) vendor_id: Option<String>,
    pub(crate) model_name: Option<String>,
    pub(crate) family: Option<u32>,
    pub(crate) model: Option<u32>,
    pub(crate) stepping: Option<u32>,
}

#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
pub(crate) fn cpuid_identity() -> Option<CpuidIdentity> {
    #[cfg(target_arch = "x86")]
    use std::arch::x86::__cpuid;
    #[cfg(target_arch = "x86_64")]
    use std::arch::x86_64::__cpuid;

    let leaf0 = __cpuid(0);
    let mut vendor_bytes = Vec::with_capacity(12);
    for value in [leaf0.ebx, leaf0.edx, leaf0.ecx] {
        vendor_bytes.extend_from_slice(&value.to_le_bytes());
    }
    let vendor_id = Some(
        String::from_utf8_lossy(&vendor_bytes)
            .trim_matches(char::from(0))
            .trim()
            .to_owned(),
    )
    .filter(|value| !value.is_empty());

    let max_extended = __cpuid(0x8000_0000).eax;
    let model_name = if max_extended >= 0x8000_0004 {
        let mut brand_bytes = Vec::with_capacity(48);
        for leaf in 0x8000_0002u32..=0x8000_0004 {
            let data = __cpuid(leaf);
            for value in [data.eax, data.ebx, data.ecx, data.edx] {
                brand_bytes.extend_from_slice(&value.to_le_bytes());
            }
        }
        Some(
            String::from_utf8_lossy(&brand_bytes)
                .trim_matches(char::from(0))
                .trim()
                .to_owned(),
        )
        .filter(|value| !value.is_empty())
    } else {
        None
    };

    let eax = __cpuid(1).eax;
    let stepping = eax & 0xf;
    let base_model = (eax >> 4) & 0xf;
    let base_family = (eax >> 8) & 0xf;
    let extended_model = (eax >> 16) & 0xf;
    let extended_family = (eax >> 20) & 0xff;
    let family = if base_family == 0xf {
        base_family + extended_family
    } else {
        base_family
    };
    let model = if base_family == 0x6 || base_family == 0xf {
        (extended_model << 4) | base_model
    } else {
        base_model
    };

    Some(CpuidIdentity {
        vendor_id,
        model_name,
        family: Some(family),
        model: Some(model),
        stepping: Some(stepping),
    })
}

#[cfg(not(any(target_arch = "x86", target_arch = "x86_64")))]
pub(crate) fn cpuid_identity() -> Option<CpuidIdentity> {
    None
}

#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
pub(crate) fn hypervisor_signature() -> Option<String> {
    #[cfg(target_arch = "x86")]
    use std::arch::x86::__cpuid;
    #[cfg(target_arch = "x86_64")]
    use std::arch::x86_64::__cpuid;

    let basic = __cpuid(1);
    if basic.ecx & (1 << 31) == 0 {
        return None;
    }
    if __cpuid(0).eax < 0x4000_0000 {
        return None;
    }
    let leaf = __cpuid(0x4000_0000);
    let mut signature_bytes = Vec::with_capacity(12);
    for value in [leaf.ebx, leaf.ecx, leaf.edx] {
        signature_bytes.extend_from_slice(&value.to_le_bytes());
    }
    let signature = String::from_utf8_lossy(&signature_bytes)
        .trim_end_matches('\0')
        .trim()
        .to_owned();
    (!signature.is_empty()).then_some(signature)
}

#[cfg(not(any(target_arch = "x86", target_arch = "x86_64")))]
pub(crate) fn hypervisor_signature() -> Option<String> {
    None
}

pub(crate) fn system_info() -> SystemInfo {
    use windows::Win32::System::SystemInformation::{
        PROCESSOR_ARCHITECTURE_ALPHA, PROCESSOR_ARCHITECTURE_ALPHA64, PROCESSOR_ARCHITECTURE_AMD64,
        PROCESSOR_ARCHITECTURE_ARM, PROCESSOR_ARCHITECTURE_ARM32_ON_WIN64,
        PROCESSOR_ARCHITECTURE_ARM64, PROCESSOR_ARCHITECTURE_IA32_ON_ARM64,
        PROCESSOR_ARCHITECTURE_IA32_ON_WIN64, PROCESSOR_ARCHITECTURE_IA64,
        PROCESSOR_ARCHITECTURE_INTEL, PROCESSOR_ARCHITECTURE_MIPS, PROCESSOR_ARCHITECTURE_PPC,
    };

    let mut info = SYSTEM_INFO::default();
    unsafe { GetSystemInfo(&mut info) };

    let raw_architecture = unsafe { info.Anonymous.Anonymous.wProcessorArchitecture };
    let architecture = match raw_architecture {
        PROCESSOR_ARCHITECTURE_ALPHA => ProcessorArchitecture::Alpha,
        PROCESSOR_ARCHITECTURE_ALPHA64 => ProcessorArchitecture::Alpha64,
        PROCESSOR_ARCHITECTURE_AMD64 => ProcessorArchitecture::Amd64,
        PROCESSOR_ARCHITECTURE_ARM => ProcessorArchitecture::Arm,
        PROCESSOR_ARCHITECTURE_ARM32_ON_WIN64 => ProcessorArchitecture::Arm32OnWin64,
        PROCESSOR_ARCHITECTURE_ARM64 => ProcessorArchitecture::Arm64,
        PROCESSOR_ARCHITECTURE_IA32_ON_ARM64 => ProcessorArchitecture::Ia32OnArm64,
        PROCESSOR_ARCHITECTURE_IA32_ON_WIN64 => ProcessorArchitecture::Ia32OnWin64,
        PROCESSOR_ARCHITECTURE_IA64 => ProcessorArchitecture::Ia64,
        PROCESSOR_ARCHITECTURE_INTEL => ProcessorArchitecture::Intel,
        PROCESSOR_ARCHITECTURE_MIPS => ProcessorArchitecture::Mips,
        PROCESSOR_ARCHITECTURE_PPC => ProcessorArchitecture::Ppc,
        _ => ProcessorArchitecture::Other,
    };

    SystemInfo {
        architecture,
        num_processors: info.dwNumberOfProcessors,
    }
}

// From https://stackoverflow.com/a/43813138: With 64 or fewer logical CPUs installed, the code above works.
pub(crate) fn processor_frequencies(nb_cpus: usize) -> Vec<ProcessorFrequency> {
    let size = nb_cpus * mem::size_of::<PROCESSOR_POWER_INFORMATION>();
    let mut infos: Vec<PROCESSOR_POWER_INFORMATION> = Vec::with_capacity(nb_cpus);

    unsafe {
        if CallNtPowerInformation(
            ProcessorInformation,
            None,
            0,
            Some(infos.as_mut_ptr() as _),
            size as _,
        )
        .is_ok()
        {
            infos.set_len(nb_cpus);
            return infos
                .into_iter()
                .map(|info| ProcessorFrequency {
                    current_mhz: info.CurrentMhz as u64,
                    max_mhz: info.MaxMhz as u64,
                })
                .collect();
        }
    }
    sinf_debug!("processor_frequencies: CallNtPowerInformation failed");
    vec![ProcessorFrequency::default(); nb_cpus]
}

pub(crate) fn get_frequencies(nb_cpus: usize) -> Vec<u64> {
    processor_frequencies(nb_cpus)
        .into_iter()
        .map(|frequency| frequency.current_mhz)
        .collect()
}

fn logical_processor_info(
    relationship: windows::Win32::System::SystemInformation::LOGICAL_PROCESSOR_RELATIONSHIP,
) -> Option<Vec<u64>> {
    let mut needed = 0u32;
    unsafe {
        let _ = GetLogicalProcessorInformationEx(relationship, None, &mut needed);
    }
    if needed == 0 {
        return None;
    }

    let mut buffer = vec![0u64; (needed as usize).div_ceil(8)];
    let mut returned = needed;
    if unsafe {
        GetLogicalProcessorInformationEx(
            relationship,
            Some(buffer.as_mut_ptr().cast()),
            &mut returned,
        )
    }
    .is_err()
    {
        return None;
    }
    Some(buffer)
}

fn group_mask_to_cpus(group: u16, mask: usize) -> Vec<usize> {
    let mut cpus = Vec::new();
    for bit in 0..usize::BITS as usize {
        if mask & (1usize << bit) != 0 {
            cpus.push(group as usize * usize::BITS as usize + bit);
        }
    }
    cpus
}

fn processor_record_cpus(
    record: &windows::Win32::System::SystemInformation::SYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX,
) -> Vec<usize> {
    let relationship = unsafe { &record.Anonymous.Processor };
    let count = relationship.GroupCount.max(1) as usize;
    let masks = relationship.GroupMask.as_ptr();
    let mut cpus = Vec::new();
    for index in 0..count {
        let affinity = unsafe { *masks.add(index) };
        cpus.extend(group_mask_to_cpus(affinity.Group, affinity.Mask));
    }
    cpus.sort_unstable();
    cpus.dedup();
    cpus
}

pub(crate) fn processor_cores() -> Vec<ProcessorCoreInfo> {
    use windows::Win32::System::SystemInformation::RelationProcessorCore;

    let Some(buffer) = logical_processor_info(RelationProcessorCore) else {
        return Vec::new();
    };
    let mut cores = Vec::new();
    let mut offset = 0usize;
    let limit = buffer.len() * 8;
    while offset + 8 <= limit {
        let record = unsafe {
            &*((buffer.as_ptr() as *const u8).add(offset)
                as *const windows::Win32::System::SystemInformation::SYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX)
        };
        let size = record.Size as usize;
        if size < 8 || offset + size > limit {
            break;
        }
        if record.Relationship == RelationProcessorCore {
            cores.push(ProcessorCoreInfo {
                cpus: processor_record_cpus(record),
            });
        }
        offset += size;
    }
    cores
}

pub(crate) fn processor_packages() -> Vec<ProcessorPackageInfo> {
    use windows::Win32::System::SystemInformation::RelationProcessorPackage;

    let Some(buffer) = logical_processor_info(RelationProcessorPackage) else {
        return Vec::new();
    };
    let mut packages = Vec::new();
    let mut offset = 0usize;
    let limit = buffer.len() * 8;
    while offset + 8 <= limit {
        let record = unsafe {
            &*((buffer.as_ptr() as *const u8).add(offset)
                as *const windows::Win32::System::SystemInformation::SYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX)
        };
        let size = record.Size as usize;
        if size < 8 || offset + size > limit {
            break;
        }
        if record.Relationship == RelationProcessorPackage {
            packages.push(ProcessorPackageInfo {
                cpus: processor_record_cpus(record),
            });
        }
        offset += size;
    }
    packages
}

pub(crate) fn processor_caches() -> Vec<ProcessorCacheInfo> {
    use windows::Win32::System::SystemInformation::{
        CacheData, CacheInstruction, CacheTrace, CacheUnified, RelationCache,
    };

    let Some(buffer) = logical_processor_info(RelationCache) else {
        return Vec::new();
    };
    let mut caches = Vec::new();
    let mut offset = 0usize;
    let limit = buffer.len() * 8;
    while offset + 8 <= limit {
        let record = unsafe {
            &*((buffer.as_ptr() as *const u8).add(offset)
                as *const windows::Win32::System::SystemInformation::SYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX)
        };
        let size = record.Size as usize;
        if size < 8 || offset + size > limit {
            break;
        }
        if record.Relationship == RelationCache {
            let cache = unsafe { &record.Anonymous.Cache };
            let count = cache.GroupCount.max(1) as usize;
            let masks = unsafe { cache.Anonymous.GroupMasks.as_ptr() };
            let mut cpus = Vec::new();
            for index in 0..count {
                let affinity = unsafe { *masks.add(index) };
                cpus.extend(group_mask_to_cpus(affinity.Group, affinity.Mask));
            }
            cpus.sort_unstable();
            cpus.dedup();
            caches.push(ProcessorCacheInfo {
                level: cache.Level,
                kind: if cache.Type == CacheUnified {
                    "Unified"
                } else if cache.Type == CacheInstruction {
                    "Instruction"
                } else if cache.Type == CacheData {
                    "Data"
                } else if cache.Type == CacheTrace {
                    "Trace"
                } else {
                    "Unknown"
                }
                .to_owned(),
                size_bytes: cache.CacheSize as u64,
                shared_cpus: cpus,
            });
        }
        offset += size;
    }
    caches
}

#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
pub(crate) fn processor_flags() -> Vec<String> {
    #[cfg(target_arch = "x86")]
    use std::arch::x86::{__cpuid, __cpuid_count};
    #[cfg(target_arch = "x86_64")]
    use std::arch::x86_64::{__cpuid, __cpuid_count};

    fn push(flags: &mut Vec<String>, value: u32, bit: u32, name: &str) {
        if value & (1 << bit) != 0 {
            flags.push(name.to_owned());
        }
    }

    let mut flags = Vec::new();
    let max = __cpuid(0);
    let basic = __cpuid(1);
    push(&mut flags, basic.edx, 0, "fpu");
    push(&mut flags, basic.edx, 3, "pse");
    push(&mut flags, basic.edx, 4, "tsc");
    push(&mut flags, basic.edx, 5, "msr");
    push(&mut flags, basic.edx, 6, "pae");
    push(&mut flags, basic.edx, 8, "cx8");
    push(&mut flags, basic.edx, 9, "apic");
    push(&mut flags, basic.edx, 11, "sep");
    push(&mut flags, basic.edx, 12, "mtrr");
    push(&mut flags, basic.edx, 13, "pge");
    push(&mut flags, basic.edx, 15, "cmov");
    push(&mut flags, basic.edx, 19, "sse");
    push(&mut flags, basic.edx, 23, "mmx");
    push(&mut flags, basic.edx, 24, "fxsr");
    push(&mut flags, basic.edx, 25, "sse2");
    push(&mut flags, basic.edx, 26, "ss");
    push(&mut flags, basic.edx, 28, "htt");
    push(&mut flags, basic.ecx, 0, "sse3");
    push(&mut flags, basic.ecx, 1, "pclmulqdq");
    push(&mut flags, basic.ecx, 3, "monitor");
    push(&mut flags, basic.ecx, 5, "vmx");
    push(&mut flags, basic.ecx, 9, "ssse3");
    push(&mut flags, basic.ecx, 12, "fma");
    push(&mut flags, basic.ecx, 13, "cx16");
    push(&mut flags, basic.ecx, 19, "sse4_1");
    push(&mut flags, basic.ecx, 20, "sse4_2");
    push(&mut flags, basic.ecx, 21, "x2apic");
    push(&mut flags, basic.ecx, 22, "movbe");
    push(&mut flags, basic.ecx, 23, "popcnt");
    push(&mut flags, basic.ecx, 25, "aes");
    push(&mut flags, basic.ecx, 26, "xsave");
    push(&mut flags, basic.ecx, 27, "osxsave");
    push(&mut flags, basic.ecx, 28, "avx");
    push(&mut flags, basic.ecx, 29, "f16c");
    push(&mut flags, basic.ecx, 30, "rdrand");
    push(&mut flags, basic.ecx, 31, "hypervisor");

    if max.eax >= 7 {
        let leaf7 = __cpuid_count(7, 0);
        push(&mut flags, leaf7.ebx, 0, "fsgsbase");
        push(&mut flags, leaf7.ebx, 3, "bmi1");
        push(&mut flags, leaf7.ebx, 5, "avx2");
        push(&mut flags, leaf7.ebx, 7, "smep");
        push(&mut flags, leaf7.ebx, 8, "bmi2");
        push(&mut flags, leaf7.ebx, 9, "erms");
        push(&mut flags, leaf7.ebx, 10, "invpcid");
        push(&mut flags, leaf7.ebx, 18, "rdseed");
        push(&mut flags, leaf7.ebx, 19, "adx");
        push(&mut flags, leaf7.ebx, 20, "smap");
        push(&mut flags, leaf7.ebx, 23, "clflushopt");
        push(&mut flags, leaf7.ebx, 24, "clwb");
        push(&mut flags, leaf7.ebx, 29, "sha");
        push(&mut flags, leaf7.ecx, 0, "prefetchwt1");
        push(&mut flags, leaf7.ecx, 1, "avx512vbmi");
        push(&mut flags, leaf7.ecx, 2, "umip");
        push(&mut flags, leaf7.ecx, 3, "pku");
        push(&mut flags, leaf7.ecx, 4, "ospke");
        push(&mut flags, leaf7.ecx, 5, "waitpkg");
        push(&mut flags, leaf7.ecx, 6, "avx512_vbmi2");
        push(&mut flags, leaf7.ecx, 8, "gfni");
        push(&mut flags, leaf7.ecx, 9, "vaes");
        push(&mut flags, leaf7.ecx, 10, "vpclmulqdq");
        push(&mut flags, leaf7.ecx, 11, "avx512_vnni");
        push(&mut flags, leaf7.ecx, 12, "avx512_bitalg");
        push(&mut flags, leaf7.ecx, 14, "avx512_vpopcntdq");
        push(&mut flags, leaf7.edx, 2, "avx512_4vnniw");
        push(&mut flags, leaf7.edx, 3, "avx512_4fmaps");
        push(&mut flags, leaf7.edx, 4, "fsrm");
        push(&mut flags, leaf7.edx, 8, "avx512_vp2intersect");
        push(&mut flags, leaf7.edx, 18, "pconfig");
        push(&mut flags, leaf7.edx, 22, "amx_bf16");
        push(&mut flags, leaf7.edx, 24, "amx_tile");
        push(&mut flags, leaf7.edx, 25, "amx_int8");
    }

    let extended_max = __cpuid(0x8000_0000);
    if extended_max.eax >= 0x8000_0001 {
        let extended = __cpuid(0x8000_0001);
        push(&mut flags, extended.edx, 29, "lm");
        push(&mut flags, extended.ecx, 0, "lahf_lm");
        push(&mut flags, extended.ecx, 5, "lzcnt");
        push(&mut flags, extended.ecx, 6, "sse4a");
        push(&mut flags, extended.ecx, 8, "3dnowprefetch");
    }
    flags
}

#[cfg(not(any(target_arch = "x86", target_arch = "x86_64")))]
pub(crate) fn processor_flags() -> Vec<String> {
    Vec::new()
}

pub(crate) fn physical_core_count() -> Option<usize> {
    // The CPU count cannot be used to pre-calculate the buffer size.

    let mut needed_size = 0;
    unsafe {
        // This call always returns an error: it reports success only after writing at least one item to the buffer, which cannot happen here.
        let _err = GetLogicalProcessorInformationEx(RelationAll, None, &mut needed_size);

        let mut buf: Vec<u8> = Vec::with_capacity(needed_size as _);

        loop {
            // The length must be updated for `Vec::reserve` to add capacity when `GetLogicalProcessorInformationEx` fails because the buffer is too small.
            buf.set_len(needed_size as _);

            if GetLogicalProcessorInformationEx(
                RelationAll,
                Some(buf.as_mut_ptr().cast()),
                &mut needed_size,
            )
            .is_ok()
            {
                break;
            } else {
                let e = Error::last_os_error();
                // The function may still return a size that is too small.
                match e.raw_os_error() {
                    Some(value) if value == ERROR_INSUFFICIENT_BUFFER.0 as i32 => {}
                    _ => {
                        sinf_debug!("get_physical_core_count: GetLogicalCpuInformationEx failed");
                        return None;
                    }
                }
            }
            let reserve = if needed_size as usize > buf.capacity() {
                needed_size as usize - buf.capacity()
            } else {
                1
            };
            needed_size = match needed_size.checked_add(reserve as _) {
                Some(new_size) => new_size,
                None => {
                    sinf_debug!(
                        "get_physical_core_count: buffer size is too big ({} + {})",
                        needed_size,
                        reserve,
                    );
                    return None;
                }
            };
            buf.reserve(reserve);
        }

        buf.set_len(needed_size as _);

        let mut i = 0;
        let raw_buf = buf.as_ptr();
        let mut count = 0;
        while i < buf.len() {
            let p = &*(raw_buf.add(i) as *const SYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX);
            i += p.Size as usize;
            if p.Relationship == RelationProcessorCore {
                // Count only the physical cores.
                count += 1;
            }
        }
        Some(count)
    }
}

#[cfg(feature = "gpu")]
struct Counter {
    /// Reference count for this counter.
    count: usize,
    /// Handle to the counter.
    key: PDH_HCOUNTER,
}

#[cfg(feature = "gpu")]
unsafe impl Send for Counter {}
#[cfg(feature = "gpu")]
unsafe impl Sync for Counter {}

#[cfg(feature = "gpu")]
impl Drop for Counter {
    fn drop(&mut self) {
        unsafe {
            PdhRemoveCounter(self.key);
        }
    }
}

#[cfg(feature = "gpu")]
struct InternalQuery {
    query: PDH_HQUERY,
    event: HANDLE,
    /// Maps a counter query to `(number of users, counter)`.
    data: HashMap<String, Counter>,
}

#[cfg(feature = "gpu")]
unsafe impl Send for InternalQuery {}
#[cfg(feature = "gpu")]
unsafe impl Sync for InternalQuery {}

#[cfg(feature = "gpu")]
impl Drop for InternalQuery {
    fn drop(&mut self) {
        unsafe {
            // Remove all counters before closing the query.
            self.data.clear();

            if !self.event.is_invalid() {
                let _err = CloseHandle(self.event);
            }

            if !self.query.is_invalid() {
                PdhCloseQuery(self.query);
            }
        }
    }
}

#[cfg(feature = "gpu")]
pub(crate) struct Query {
    internal: InternalQuery,
}

#[cfg(feature = "gpu")]
impl Query {
    pub fn new(force_reload: bool) -> Option<Query> {
        let mut query = PDH_HQUERY::default();
        unsafe {
            if force_reload {
                PdhEnumObjectsW(
                    PCWSTR::null(),
                    PCWSTR::null(),
                    None,
                    &mut 0,
                    PERF_DETAIL_NOVICE,
                    true,
                );
            }
            if PdhOpenQueryW(PCWSTR::null(), 0, &mut query) == ERROR_SUCCESS.0 {
                let q = InternalQuery {
                    query,
                    event: HANDLE::default(),
                    data: HashMap::new(),
                };
                Some(Query { internal: q })
            } else {
                sinf_debug!("Query::new: PdhOpenQueryW failed");
                None
            }
        }
    }

    #[allow(clippy::ptr_arg)]
    pub fn get(&self, name: &str) -> Option<f32> {
        if let Some(counter) = self.internal.data.get(name) {
            unsafe {
                let mut display_value = mem::MaybeUninit::<PDH_FMT_COUNTERVALUE>::uninit();

                return if PdhGetFormattedCounterValue(
                    counter.key,
                    PDH_FMT_DOUBLE,
                    None,
                    display_value.as_mut_ptr(),
                ) == ERROR_SUCCESS.0
                {
                    let display_value = display_value.assume_init();
                    Some(display_value.Anonymous.doubleValue as f32)
                } else {
                    sinf_debug!("Query::get: PdhGetFormattedCounterValue failed");
                    Some(0.)
                };
            }
        }
        None
    }

    #[cfg(feature = "gpu")]
    pub fn get_array(&self, name: &str) -> Option<Vec<f32>> {
        use windows::Win32::System::Performance::{
            PDH_FMT_COUNTERVALUE_ITEM_W, PdhGetFormattedCounterArrayW,
        };

        let counter = self.internal.data.get(name)?;

        let mut buffer_size = 0u32;
        let mut item_count = 0u32;

        unsafe {
            PdhGetFormattedCounterArrayW(
                counter.key,
                PDH_FMT_DOUBLE,
                &mut buffer_size,
                &mut item_count,
                None,
            );

            if buffer_size == 0 || item_count == 0 {
                return None;
            }

            let mut buffer = vec![0u8; buffer_size as usize];

            let status = PdhGetFormattedCounterArrayW(
                counter.key,
                PDH_FMT_DOUBLE,
                &mut buffer_size,
                &mut item_count,
                Some(buffer.as_mut_ptr() as *mut PDH_FMT_COUNTERVALUE_ITEM_W),
            );

            if status != ERROR_SUCCESS.0 {
                return None;
            }
            let items = std::slice::from_raw_parts(
                buffer.as_ptr() as *const PDH_FMT_COUNTERVALUE_ITEM_W,
                item_count as usize,
            );
            let mut output = Vec::with_capacity(items.len());
            for item in items {
                output.push(item.FmtValue.Anonymous.doubleValue as f32)
            }
            Some(output)
        }
    }

    #[allow(clippy::ptr_arg)]
    pub fn add_english_counter(&mut self, name: &str) -> bool {
        if let Some(counter) = self.internal.data.get_mut(name) {
            counter.count += 1;
            return true;
        }
        unsafe {
            let mut key = PDH_HCOUNTER::default();
            let counter_key = name
                .encode_utf16()
                .chain(std::iter::once(0))
                .collect::<Vec<_>>();
            let ret = PdhAddEnglishCounterW(
                self.internal.query,
                PCWSTR::from_raw(counter_key.as_ptr()),
                0,
                &mut key,
            );
            if ret == ERROR_SUCCESS.0 {
                self.internal
                    .data
                    .insert(name.to_owned(), Counter { count: 1, key });
            } else {
                sinf_debug!(
                    "Query::add_english_counter: failed to add counter {name:?}: {ret:x}...",
                );
                return false;
            }
        }
        true
    }

    #[cfg(feature = "gpu")]
    pub fn remove_counter(&mut self, name: &str) {
        let mut need_removal = false;
        if let Some(counter) = self.internal.data.get_mut(name) {
            counter.count -= 1;
            need_removal = counter.count < 1;
        }
        if need_removal {
            self.internal.data.remove(name);
        }
    }

    pub fn refresh(&self) {
        unsafe {
            if PdhCollectQueryData(self.internal.query) != ERROR_SUCCESS.0 {
                sinf_debug!("failed to refresh CPU data");
            }
        }
    }
}

fn get_vendor_id_not_great(info: &SystemInfo) -> String {
    match info.architecture {
        ProcessorArchitecture::Intel => "Intel x86",
        ProcessorArchitecture::Mips => "MIPS",
        ProcessorArchitecture::Alpha => "RISC Alpha",
        ProcessorArchitecture::Ppc => "PPC",
        ProcessorArchitecture::Arm => "ARM",
        ProcessorArchitecture::Ia64 => "Intel Itanium-based x64",
        ProcessorArchitecture::Alpha64 => "RISC Alpha x64",
        ProcessorArchitecture::Amd64 => "(Intel or AMD) x64",
        ProcessorArchitecture::Ia32OnWin64 => "Intel Itanium-based x86",
        ProcessorArchitecture::Arm64 => "ARM x64",
        ProcessorArchitecture::Arm32OnWin64 => "ARM",
        ProcessorArchitecture::Ia32OnArm64 => "Intel Itanium-based x86",
        ProcessorArchitecture::Other => "unknown",
    }
    .to_owned()
}

#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
pub(crate) fn get_vendor_id_and_brand(info: &SystemInfo) -> (String, String) {
    #[cfg(target_arch = "x86")]
    use std::arch::x86::__cpuid;
    #[cfg(target_arch = "x86_64")]
    use std::arch::x86_64::__cpuid;

    unsafe fn add_u32(v: &mut Vec<u8>, i: u32) {
        let i = &i as *const u32 as *const u8;
        unsafe {
            v.push(*i);
            v.push(*i.offset(1));
            v.push(*i.offset(2));
            v.push(*i.offset(3));
        }
    }

    unsafe {
        // First, attempt to read the complete name.
        let res = __cpuid(0x80000000);
        let n_ex_ids = res.eax;
        let brand = if n_ex_ids >= 0x80000004 {
            let mut extdata = Vec::with_capacity(5);

            for i in 0x80000000..=n_ex_ids {
                extdata.push(__cpuid(i));
            }

            // 4 * u32 * nb_entries
            let mut out = Vec::with_capacity(4 * std::mem::size_of::<u32>() * 3);
            for data in extdata.iter().take(5).skip(2) {
                add_u32(&mut out, data.eax);
                add_u32(&mut out, data.ebx);
                add_u32(&mut out, data.ecx);
                add_u32(&mut out, data.edx);
            }
            let mut pos = 0;
            for e in out.iter() {
                if *e == 0 {
                    break;
                }
                pos += 1;
            }
            match std::str::from_utf8(&out[..pos]) {
                Ok(s) => s.to_owned(),
                _ => String::new(),
            }
        } else {
            String::new()
        };

        // The full name was unavailable; fall back to the short version.
        let res = __cpuid(0);
        let mut x = Vec::with_capacity(3 * std::mem::size_of::<u32>());
        add_u32(&mut x, res.ebx);
        add_u32(&mut x, res.edx);
        add_u32(&mut x, res.ecx);
        let mut pos = 0;
        for e in x.iter() {
            if *e == 0 {
                break;
            }
            pos += 1;
        }
        let vendor_id = match std::str::from_utf8(&x[..pos]) {
            Ok(s) => s.to_owned(),
            Err(_) => get_vendor_id_not_great(info),
        };
        (vendor_id, brand)
    }
}

#[cfg(all(not(target_arch = "x86_64"), not(target_arch = "x86")))]
pub(crate) fn get_vendor_id_and_brand(info: &SystemInfo) -> (String, String) {
    const HKEY_PROCESSOR: &str = r"HARDWARE\DESCRIPTION\System\CentralProcessor\0";

    let vendor_id = get_reg_string_value(HKEY_PROCESSOR, "VendorIdentifier")
        .unwrap_or_else(|| get_vendor_id_not_great(info));
    let brand = get_reg_string_value(HKEY_PROCESSOR, "ProcessorNameString").unwrap_or_default();
    (vendor_id, brand)
}
