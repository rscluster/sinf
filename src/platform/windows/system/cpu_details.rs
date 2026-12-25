use crate::sys::ffi::cpu::{
    cpuid_identity, processor_caches, processor_cores, processor_flags, processor_frequencies,
    processor_packages,
};
use crate::sys::ffi::power::active_scheme_info;
use crate::sys::ffi::system::{get_reg_binary_value, get_reg_string_value};
use crate::{Cpu, CpuCache, CpuCore, CpuDetails, CpuSocket, CpuState};

const PROCESSOR_KEY: &str = r"HARDWARE\DESCRIPTION\System\CentralProcessor\0";

pub(crate) fn cpu_details(cpus: &[Cpu]) -> CpuDetails {
    // Callers that refresh memory only (xfetch) have no CPU list; the
    // power-scheme and frequency queries only feed `per_cpu` and cost RPC
    // round-trips, so skip them when there is nothing to fill.
    let (frequencies, scheme) = if cpus.is_empty() {
        (Vec::new(), None)
    } else {
        (processor_frequencies(cpus.len()), active_scheme_info())
    };
    let governor = scheme.as_ref().and_then(|scheme| scheme.name.clone());
    let min_percent = scheme
        .as_ref()
        .and_then(|scheme| scheme.throttle_min_percent);
    let per_cpu = cpus
        .iter()
        .enumerate()
        .map(|(index, cpu)| {
            let frequency = frequencies.get(index).copied().unwrap_or_default();
            let max_mhz = if frequency.max_mhz > 0 {
                frequency.max_mhz
            } else {
                cpu.frequency()
            };
            CpuState {
                cpu_index: index,
                governor: governor.clone(),
                min_frequency_mhz: min_percent
                    .map(|percent| max_mhz.saturating_mul(u64::from(percent)) / 100)
                    .filter(|value| *value > 0),
                max_frequency_mhz: Some(max_mhz),
                temperature_celsius: None,
                power_watts: None,
            }
        })
        .collect();

    let cores = processor_cores();
    let packages = processor_packages();
    let mut sockets = Vec::new();
    if packages.is_empty() {
        if !cores.is_empty() {
            sockets.push(CpuSocket {
                id: 0,
                cores: cores
                    .into_iter()
                    .enumerate()
                    .map(|(index, core)| CpuCore {
                        id: index as u32,
                        cpus: core.cpus,
                    })
                    .collect(),
            });
        }
    } else {
        for (package_index, package) in packages.into_iter().enumerate() {
            let mut socket_cores = Vec::new();
            for (core_index, core) in cores.iter().enumerate() {
                if core.cpus.iter().any(|cpu| package.cpus.contains(cpu)) {
                    socket_cores.push(CpuCore {
                        id: core_index as u32,
                        cpus: core.cpus.clone(),
                    });
                }
            }
            if !socket_cores.is_empty() {
                sockets.push(CpuSocket {
                    id: package_index as u32,
                    cores: socket_cores,
                });
            }
        }
    }

    let caches = processor_caches()
        .into_iter()
        .filter(|cache| cache.size_bytes > 0)
        .map(|cache| CpuCache {
            level: cache.level,
            kind: cache.kind,
            size_bytes: cache.size_bytes,
            shared_cpus: cache.shared_cpus,
        })
        .collect();

    #[cfg(feature = "component")]
    let temperature_celsius = crate::sys::component::current_temperature();
    #[cfg(not(feature = "component"))]
    let temperature_celsius = None;

    let cpuid = cpuid_identity().unwrap_or_default();
    let registry_vendor = get_reg_string_value(PROCESSOR_KEY, "VendorIdentifier")
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty());
    let registry_name = get_reg_string_value(PROCESSOR_KEY, "ProcessorNameString")
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty());
    let identifier = get_reg_string_value(PROCESSOR_KEY, "Identifier");
    let (id_family, id_model, id_stepping) = identifier
        .as_deref()
        .map(parse_cpu_identifier)
        .unwrap_or((None, None, None));
    let microcode = get_reg_binary_value(PROCESSOR_KEY, "Update Revision")
        .or_else(|| get_reg_binary_value(PROCESSOR_KEY, "Previous Update Revision"))
        .as_deref()
        .and_then(microcode_from_bytes);

    CpuDetails {
        flags: processor_flags(),
        sockets,
        caches,
        per_cpu,
        temperature_celsius,
        power_watts: None,
        vendor_id: cpuid.vendor_id.or(registry_vendor),
        model_name: cpuid.model_name.or(registry_name),
        family: cpuid.family.or(id_family),
        model: cpuid.model.or(id_model),
        stepping: cpuid.stepping.or(id_stepping),
        microcode,
    }
}

fn parse_cpu_identifier(identifier: &str) -> (Option<u32>, Option<u32>, Option<u32>) {
    let tokens = identifier.split_whitespace().collect::<Vec<_>>();
    let mut family = None;
    let mut model = None;
    let mut stepping = None;
    for pair in tokens.windows(2) {
        match pair[0] {
            "Family" => family = pair[1].parse().ok(),
            "Model" => model = pair[1].parse().ok(),
            "Stepping" => stepping = pair[1].parse().ok(),
            _ => {}
        }
    }
    (family, model, stepping)
}

fn microcode_from_bytes(bytes: &[u8]) -> Option<String> {
    let value = match bytes.len() {
        4 => u64::from(u32::from_le_bytes(bytes.try_into().ok()?)),
        8 => u64::from_le_bytes(bytes.try_into().ok()?),
        _ => return None,
    };
    (value != 0).then(|| format!("0x{value:x}"))
}

#[cfg(test)]
mod tests {
    use super::{microcode_from_bytes, parse_cpu_identifier};

    #[test]
    fn parses_cpu_identifier() {
        assert_eq!(
            parse_cpu_identifier("Intel64 Family 6 Model 183 Stepping 1"),
            (Some(6), Some(183), Some(1))
        );
        assert_eq!(
            parse_cpu_identifier("AuthenticAMD Family 25 Model 68 Stepping 1"),
            (Some(25), Some(68), Some(1))
        );
        assert_eq!(parse_cpu_identifier("unknown"), (None, None, None));
    }

    #[test]
    fn formats_microcode_revision() {
        assert_eq!(
            microcode_from_bytes(&[0x37, 0x01, 0x00, 0x00]).as_deref(),
            Some("0x137")
        );
        assert_eq!(
            microcode_from_bytes(&[0x08, 0x10, 0xa4, 0x00, 0x00, 0x00, 0x00, 0x00]).as_deref(),
            Some("0xa41008")
        );
        assert_eq!(microcode_from_bytes(&[0; 4]), None);
        assert_eq!(microcode_from_bytes(&[1, 2]), None);
    }
}
