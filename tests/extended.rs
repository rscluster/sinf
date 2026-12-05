#![cfg(any(
    target_os = "linux",
    target_os = "android",
    target_os = "macos",
    target_os = "ios",
    target_os = "freebsd",
    target_os = "netbsd",
    windows
))]

#[cfg(feature = "system")]
#[test]
fn memory_and_cpu_details_do_not_panic() {
    let system = sinf::system::System::new_all().unwrap();
    let memory = system.memory_details();
    assert!(memory.total >= memory.available);
    #[cfg(any(target_os = "linux", target_os = "android"))]
    assert!(memory.total > 0);
    let cpu = system.cpu_details();
    assert_eq!(cpu.per_cpu.len(), system.cpus().len());
    #[cfg(any(target_os = "linux", target_os = "android"))]
    assert!(!cpu.flags.is_empty());
}

#[cfg(feature = "system")]
#[test]
fn process_extended_information_does_not_panic() {
    let mut system = sinf::system::System::new().unwrap();
    system.refresh_processes(sinf::system::ProcessesToUpdate::All, true);
    let Some(process) = system.process(sinf::system::get_current_pid().unwrap()) else {
        return;
    };
    #[cfg(any(target_os = "linux", target_os = "android"))]
    assert!(process.open_files_list().is_some());
    let _ = process.open_files_list();
    let _ = process.priority();
    let _ = process.nice();
    let _ = process.affinity();
    let _ = process.io();
    let _ = process.namespaces();
    let _ = process.security_context();
    let _ = process.network_usage();
}

#[cfg(feature = "disk")]
#[test]
fn disk_details_do_not_panic() {
    let disks = sinf::disk::Disks::new_with_refreshed_list().unwrap();
    for disk in &disks {
        let _ = disk.health();
        let _ = disk.inodes();
        let _ = disk.mount_options();
        let _ = disk.io();
        let _ = disk.partitions();
    }
    let _ = disks.partitions();
}

#[cfg(feature = "network")]
#[test]
fn network_details_do_not_panic() {
    let networks = sinf::network::Networks::new_with_refreshed_list().unwrap();
    let _ = networks.routes();
    let _ = networks.dns_servers();
    let _ = networks.connections();
    for data in networks.values() {
        let _ = data.wireless();
    }
}
