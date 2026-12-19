use std::fs;
use std::path::Path;

use crate::VirtualizationInfo;

const DMI_DIR: &str = "/sys/class/dmi/id";
const CONTAINER_MARKERS: &[(&str, &str)] = &[
    ("kubepods", "Kubernetes"),
    ("libpod", "Podman"),
    ("docker", "Docker"),
    ("lxc", "LXC"),
    ("systemd-nspawn", "systemd-nspawn"),
    ("machine.slice", "systemd-nspawn"),
    ("nspawn", "systemd-nspawn"),
    ("containerd", "containerd"),
    ("cri-o", "CRI-O"),
    ("crio", "CRI-O"),
    ("podman", "Podman"),
];

pub(crate) fn virtualization() -> VirtualizationInfo {
    virtualization_with(
        Path::new(DMI_DIR),
        Path::new("/"),
        Path::new("/proc/self/cgroup"),
    )
}

fn virtualization_with(dmi_dir: &Path, root: &Path, cgroup_file: &Path) -> VirtualizationInfo {
    let dmi_values = dmi_values(dmi_dir);
    let hypervisor = detect_hypervisor(&dmi_values).map(str::to_owned);
    let container = detect_container(root, cgroup_file).map(str::to_owned);
    VirtualizationInfo {
        hypervisor,
        container,
    }
}

fn dmi_values(dmi_dir: &Path) -> Vec<String> {
    ["product_name", "sys_vendor", "bios_vendor", "board_vendor"]
        .into_iter()
        .filter_map(|name| fs::read_to_string(dmi_dir.join(name)).ok())
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
        .collect()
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

fn detect_hypervisor(fields: &[String]) -> Option<&'static str> {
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

fn detect_container_cgroup(content: &str) -> Option<&'static str> {
    let lower = content.to_ascii_lowercase();
    CONTAINER_MARKERS
        .iter()
        .find_map(|(marker, name)| lower.contains(marker).then_some(*name))
}

fn detect_container(root: &Path, cgroup_file: &Path) -> Option<&'static str> {
    if root.join(".dockerenv").exists() {
        return Some("Docker");
    }
    if root.join("run/.containerenv").exists() {
        return Some("Podman");
    }
    let content = fs::read_to_string(cgroup_file).ok()?;
    detect_container_cgroup(&content)
}

#[cfg(test)]
mod tests {
    use std::fs::write;

    use tempfile::tempdir;

    use super::{detect_container, detect_hypervisor, virtualization_with};

    fn fields(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| (*value).to_owned()).collect()
    }

    #[test]
    fn detects_known_hypervisors() {
        assert_eq!(
            detect_hypervisor(&fields(&["Standard PC", "QEMU", "SeaBIOS"])),
            Some("QEMU/KVM")
        );
        assert_eq!(
            detect_hypervisor(&fields(&["VMware Virtual Platform", "VMware, Inc."])),
            Some("VMware")
        );
        assert_eq!(
            detect_hypervisor(&fields(&["VirtualBox", "innotek GmbH"])),
            Some("VirtualBox")
        );
        assert_eq!(
            detect_hypervisor(&fields(&["Virtual Machine", "Microsoft Corporation"])),
            Some("Microsoft Hyper-V")
        );
        assert_eq!(
            detect_hypervisor(&fields(&["HVM domU", "Xen"])),
            Some("Xen")
        );
        assert_eq!(detect_hypervisor(&fields(&["Bochs"])), Some("Bochs"));
        assert_eq!(
            detect_hypervisor(&fields(&["Parallels Virtual Platform"])),
            Some("Parallels")
        );
        assert_eq!(
            detect_hypervisor(&fields(&["Amazon EC2", "c5.large"])),
            Some("Amazon EC2")
        );
        assert_eq!(
            detect_hypervisor(&fields(&["Google", "Google Compute Engine"])),
            Some("Google Compute Engine")
        );
        assert_eq!(
            detect_hypervisor(&fields(&["OpenStack Nova"])),
            Some("OpenStack")
        );
        assert_eq!(detect_hypervisor(&fields(&["bhyve"])), Some("bhyve"));
        assert_eq!(
            detect_hypervisor(&fields(&["Apple Virtualization Generic Platform"])),
            Some("Apple Virtualization")
        );
        assert_eq!(
            detect_hypervisor(&fields(&["ASUS TUF Gaming", "ASUSTeK COMPUTER INC."])),
            None
        );
    }

    #[test]
    fn detects_containers_from_markers_and_cgroup() {
        let root = tempdir().unwrap();
        let cgroup = root.path().join("cgroup");
        write(&cgroup, "0::/user.slice/session.scope\n").unwrap();
        assert_eq!(detect_container(root.path(), &cgroup), None);

        write(&cgroup, "0::/kubepods/burstable/pod/docker-123\n").unwrap();
        assert_eq!(detect_container(root.path(), &cgroup), Some("Kubernetes"));

        write(&cgroup, "0::/system.slice/docker-123.scope\n").unwrap();
        assert_eq!(detect_container(root.path(), &cgroup), Some("Docker"));

        write(&cgroup, "0::/machine.slice/systemd-nspawn@test.service\n").unwrap();
        assert_eq!(
            detect_container(root.path(), &cgroup),
            Some("systemd-nspawn")
        );

        write(&cgroup, "0::/libpod-123\n").unwrap();
        assert_eq!(detect_container(root.path(), &cgroup), Some("Podman"));

        write(root.path().join(".dockerenv"), "").unwrap();
        assert_eq!(detect_container(root.path(), &cgroup), Some("Docker"));

        std::fs::remove_file(root.path().join(".dockerenv")).unwrap();
        let run = root.path().join("run");
        std::fs::create_dir_all(&run).unwrap();
        write(run.join(".containerenv"), "").unwrap();
        write(&cgroup, "0::/user.slice/\n").unwrap();
        assert_eq!(detect_container(root.path(), &cgroup), Some("Podman"));
    }

    #[test]
    fn virtualization_with_injected_paths() {
        let dir = tempdir().unwrap();
        let dmi = dir.path().join("dmi");
        std::fs::create_dir_all(&dmi).unwrap();
        write(dmi.join("sys_vendor"), "QEMU\n").unwrap();
        write(dmi.join("product_name"), "Standard PC\n").unwrap();
        let root = dir.path().join("root");
        std::fs::create_dir_all(&root).unwrap();
        let cgroup = dir.path().join("cgroup");
        write(&cgroup, "0::/docker/abc\n").unwrap();

        let info = virtualization_with(&dmi, &root, &cgroup);
        assert_eq!(info.hypervisor.as_deref(), Some("QEMU/KVM"));
        assert_eq!(info.container.as_deref(), Some("Docker"));
    }
}
