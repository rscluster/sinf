use crate::VirtualizationInfo;
use crate::sys::ffi::cpu::hypervisor_signature;
use crate::sys::ffi::get_smbios_table;
use crate::sys::ffi::system::get_reg_string_value;

use super::super::smbios::{parse_smbios_raw, string_value};

const BIOS_KEY: &str = r"HARDWARE\DESCRIPTION\System\BIOS";

pub(crate) fn virtualization() -> VirtualizationInfo {
    detect()
}

fn detect() -> VirtualizationInfo {
    let fields = firmware_fields();
    let hypervisor = detect_hypervisor_from_fields(&fields)
        .map(str::to_owned)
        .or_else(|| {
            hypervisor_signature()
                .and_then(|signature| detect_hypervisor_from_signature(&signature))
                .map(str::to_owned)
        });
    let container = detect_container_from_env(|name| std::env::var(name).ok()).map(str::to_owned);
    VirtualizationInfo {
        hypervisor,
        container,
    }
}

fn push_unique(fields: &mut Vec<String>, value: Option<String>) {
    let Some(value) = value.map(|value| value.trim().to_owned()) else {
        return;
    };
    if !value.is_empty() && !fields.iter().any(|existing| existing == &value) {
        fields.push(value);
    }
}

fn firmware_fields() -> Vec<String> {
    let mut fields = Vec::new();
    for name in [
        "BIOSVendor",
        "BIOSVersion",
        "SystemManufacturer",
        "SystemProductName",
        "BaseBoardManufacturer",
        "BaseBoardProduct",
    ] {
        push_unique(&mut fields, get_reg_string_value(BIOS_KEY, name));
    }

    if let Some(table) = get_smbios_table() {
        for (kind, indexes) in [
            (0u8, &[4u8, 5u8][..]),
            (1, &[4, 5, 6][..]),
            (2, &[4, 5, 6][..]),
        ] {
            if let Some((data, strings)) = parse_smbios_raw(&table, kind) {
                for &index in indexes {
                    if let Some(byte) = data.get(index as usize) {
                        push_unique(&mut fields, string_value(&strings, *byte));
                    }
                }
            }
        }
    }
    fields
}

fn contains_field(fields: &[String], needle: &str) -> bool {
    fields.iter().any(|field| field.contains(needle))
}

fn has_xen(fields: &[String]) -> bool {
    fields.iter().any(|field| {
        field == "xen"
            || field.starts_with("xen ")
            || field.contains("xen hvm")
            || field.contains("xenserver")
    })
}

fn detect_hypervisor_from_fields(fields: &[String]) -> Option<&'static str> {
    let lower: Vec<String> = fields
        .iter()
        .map(|field| field.to_ascii_lowercase())
        .collect();

    if contains_field(&lower, "amazon ec2") {
        return Some("Amazon EC2");
    }
    if contains_field(&lower, "google compute engine") {
        return Some("Google Compute Engine");
    }
    if contains_field(&lower, "openstack") {
        return Some("OpenStack");
    }
    if contains_field(&lower, "vmware") {
        return Some("VMware");
    }
    if contains_field(&lower, "virtualbox") || contains_field(&lower, "innotek") {
        return Some("VirtualBox");
    }
    if contains_field(&lower, "hyper-v")
        || contains_field(&lower, "hyperv")
        || (contains_field(&lower, "microsoft") && contains_field(&lower, "virtual machine"))
    {
        return Some("Microsoft Hyper-V");
    }
    if contains_field(&lower, "parallels") {
        return Some("Parallels");
    }
    if contains_field(&lower, "apple virtualization")
        || (contains_field(&lower, "apple") && contains_field(&lower, "virtualization"))
    {
        return Some("Apple Virtualization");
    }
    if contains_field(&lower, "qemu") || contains_field(&lower, "kvm") {
        return Some("QEMU/KVM");
    }
    if contains_field(&lower, "bochs") {
        return Some("Bochs");
    }
    if has_xen(&lower) {
        return Some("Xen");
    }
    if contains_field(&lower, "bhyve") {
        return Some("bhyve");
    }

    None
}

fn detect_hypervisor_from_signature(signature: &str) -> Option<&'static str> {
    match signature.trim_matches('\0').trim() {
        "VMwareVMware" => Some("VMware"),
        "Microsoft Hv" => Some("Microsoft Hyper-V"),
        "KVMKVMKVM" | "TCGTCGTCGTCG" => Some("QEMU/KVM"),
        "XenVMMXenVMM" => Some("Xen"),
        "VBoxVBoxVBox" => Some("VirtualBox"),
        "bhyve bhyve" => Some("bhyve"),
        "lrpepyh vr" => Some("Parallels"),
        "ACRNACRNACRN" => Some("ACRN"),
        _ => None,
    }
}

fn detect_container_from_env<F>(get: F) -> Option<&'static str>
where
    F: Fn(&str) -> Option<String>,
{
    let value = |name: &str| {
        get(name)
            .map(|value| value.trim().to_owned())
            .filter(|value| !value.is_empty())
    };

    if value("KUBERNETES_SERVICE_HOST").is_some() {
        return Some("Kubernetes");
    }
    if value("DOCKER_CONTAINER").is_some() {
        return Some("Docker");
    }
    if value("CONTAINER_SANDBOX_MOUNT_POINT").is_some() {
        return Some("Windows Container");
    }
    if let Some(user) = value("USERNAME")
        && (user.eq_ignore_ascii_case("ContainerAdministrator")
            || user.eq_ignore_ascii_case("ContainerUser"))
    {
        return Some("Windows Container");
    }
    None
}

#[cfg(test)]
mod tests {
    use super::{
        detect_container_from_env, detect_hypervisor_from_fields, detect_hypervisor_from_signature,
    };

    fn fields(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| (*value).to_owned()).collect()
    }

    #[test]
    fn detects_known_hypervisors() {
        assert_eq!(
            detect_hypervisor_from_fields(&fields(&["Standard PC (Q35 + ICH9, 2009)", "QEMU"])),
            Some("QEMU/KVM")
        );
        assert_eq!(
            detect_hypervisor_from_fields(&fields(&["VMware Virtual Platform", "VMware, Inc."])),
            Some("VMware")
        );
        assert_eq!(
            detect_hypervisor_from_fields(&fields(&["VirtualBox", "innotek GmbH"])),
            Some("VirtualBox")
        );
        assert_eq!(
            detect_hypervisor_from_fields(&fields(&["Virtual Machine", "Microsoft Corporation"])),
            Some("Microsoft Hyper-V")
        );
        assert_eq!(
            detect_hypervisor_from_fields(&fields(&["HVM domU", "Xen"])),
            Some("Xen")
        );
        assert_eq!(
            detect_hypervisor_from_fields(&fields(&["ASUS TUF Gaming", "ASUSTeK COMPUTER INC."])),
            None
        );
    }

    #[test]
    fn detects_cpuid_signatures() {
        assert_eq!(
            detect_hypervisor_from_signature("Microsoft Hv"),
            Some("Microsoft Hyper-V")
        );
        assert_eq!(
            detect_hypervisor_from_signature("KVMKVMKVM"),
            Some("QEMU/KVM")
        );
        assert_eq!(
            detect_hypervisor_from_signature("VMwareVMware"),
            Some("VMware")
        );
        assert_eq!(detect_hypervisor_from_signature("UnknownSig"), None);
    }

    #[test]
    fn detects_containers_from_environment() {
        let env = |pairs: &'static [(&'static str, &'static str)]| {
            move |name: &str| {
                pairs
                    .iter()
                    .find_map(|(key, value)| (*key == name).then(|| (*value).to_owned()))
            }
        };
        assert_eq!(detect_container_from_env(env(&[])), None);
        assert_eq!(
            detect_container_from_env(env(&[("KUBERNETES_SERVICE_HOST", "10.0.0.1")])),
            Some("Kubernetes")
        );
        assert_eq!(
            detect_container_from_env(env(&[("DOCKER_CONTAINER", "1")])),
            Some("Docker")
        );
        assert_eq!(
            detect_container_from_env(env(&[("USERNAME", "ContainerAdministrator")])),
            Some("Windows Container")
        );
    }
}
