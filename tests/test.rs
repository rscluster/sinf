//! Consolidated usage examples that used to live in per-method doc comments.

#[cfg(feature = "system")]
#[test]
fn system_usage() {
    use sinf::system::{RefreshKind, System};

    let Ok(mut sys) = System::new_with_specifics(RefreshKind::everything()) else {
        return;
    };
    sys.refresh_all();

    let _ = System::name();
    let _ = System::os_version();
    let _ = System::host_name();
    let _ = sys.used_memory();
    let _ = sys.total_memory();
    let _ = sys.cpus().len();
    let _ = sys.global_cpu_usage();
    if let Some((pid, process)) = sys.processes().iter().next() {
        let _ = (pid, process.name());
    }
}

#[cfg(feature = "system")]
#[test]
fn process_usage() {
    use sinf::system::{System, get_current_pid};

    let Ok(sys) = System::new_all() else {
        return;
    };
    let Ok(pid) = get_current_pid() else {
        return;
    };
    let Some(process) = sys.process(pid) else {
        return;
    };

    let _ = process.name();
    let _ = process.exe();
    let _ = process.cmd();
    let _ = process.cpu_usage();
    let _ = process.disk_usage();
    let _ = process.memory();
    let _ = process.user_id();
}

#[cfg(feature = "system")]
#[test]
fn refresh_kinds_usage() {
    use sinf::system::{
        CpuRefreshKind, MemoryRefreshKind, ProcessRefreshKind, RefreshKind, UpdateKind,
    };

    let kind = RefreshKind::nothing()
        .with_memory(MemoryRefreshKind::everything())
        .with_cpu(CpuRefreshKind::everything())
        .with_processes(ProcessRefreshKind::nothing().with_exe(UpdateKind::OnlyIfNotSet));

    assert!(kind.memory().is_some());
    assert!(kind.cpu().is_some());
    assert!(kind.processes().is_some());

    let kind = kind.without_memory().without_cpu().without_processes();
    assert!(kind.memory().is_none());
    assert!(kind.cpu().is_none());
    assert!(kind.processes().is_none());
}

#[cfg(feature = "disk")]
#[test]
fn disk_usage() {
    use sinf::disk::Disks;

    let Ok(disks) = Disks::new_with_refreshed_list() else {
        return;
    };
    for disk in &disks {
        let _ = disk.name();
        let _ = disk.file_system();
        let _ = disk.available_space();
        let _ = disk.total_space();
        let _ = disk.usage();
    }
}

#[cfg(feature = "network")]
#[test]
fn network_usage() {
    use sinf::network::Networks;

    let Ok(networks) = Networks::new_with_refreshed_list() else {
        return;
    };
    for (name, data) in &networks {
        let _ = name;
        let _ = data.total_received();
        let _ = data.total_transmitted();
        let _ = data.mac_address();
        let _ = data.ip_networks();
    }
    if let Ok(addresses) = Networks::new_with_refreshed_addresses() {
        for (name, data) in &addresses {
            let _ = (name, data.mac_address(), data.ip_networks());
        }
    }
}

#[cfg(feature = "user")]
#[test]
fn user_usage() {
    use sinf::user::{Groups, Users};

    if let Ok(users) = Users::new_with_refreshed_list() {
        for user in &users {
            let _ = user.name();
            let _ = users.get_user_by_id(user.id());
        }
    }
    if let Ok(groups) = Groups::new_with_refreshed_list() {
        for group in &groups {
            let _ = group.name();
        }
    }
}

#[cfg(feature = "component")]
#[test]
fn component_usage() {
    use sinf::component::Components;

    let Ok(components) = Components::new_with_refreshed_list() else {
        return;
    };
    for component in &components {
        let _ = component.label();
        let _ = component.temperature();
        let _ = component.max();
    }
}

#[cfg(feature = "gpu")]
#[test]
fn gpu_usage() {
    use sinf::gpu::Gpus;

    let Ok(gpus) = Gpus::new_with_refreshed_list() else {
        return;
    };
    for gpu in &gpus {
        let _ = gpu.model();
        let _ = gpu.vendor();
        let _ = (gpu.used_memory(), gpu.total_memory());
        let _ = gpu.usage();
        let _ = gpu.pci();
    }
    if let Ok(names) = Gpus::new_with_refreshed_names() {
        for gpu in &names {
            let _ = (gpu.model(), gpu.vendor(), gpu.pci());
        }
    }
}

#[cfg(feature = "hardware")]
#[test]
fn hardware_refresh_kind_usage() {
    use sinf::hardware::{Hardware, HardwareRefreshKind};

    let kind = HardwareRefreshKind::nothing().with_firmware();
    assert!(kind.firmware());
    assert!(!kind.pci_devices());
    let _ = Hardware::new_with_specifics(kind);
}
