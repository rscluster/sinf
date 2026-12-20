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
    #[cfg(any(target_os = "linux", target_os = "android", windows))]
    assert!(memory.total > 0);
    let cpu = system.cpu_details();
    assert_eq!(cpu.per_cpu.len(), system.cpus().len());
    #[cfg(any(target_os = "linux", target_os = "android"))]
    assert!(!cpu.flags.is_empty());
    #[cfg(all(windows, any(target_arch = "x86", target_arch = "x86_64")))]
    {
        assert!(!cpu.flags.is_empty());
        assert!(!cpu.sockets.is_empty());
        assert!(!cpu.caches.is_empty());
        assert!(cpu.vendor_id.is_some());
        assert!(cpu.model_name.is_some());
        assert!(cpu.family.is_some());
        assert!(cpu.model.is_some());
        assert!(cpu.stepping.is_some());
        assert!(cpu.microcode.is_some());
    }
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

    #[cfg(target_os = "macos")]
    {
        assert!(process.tasks().is_some_and(|tasks| !tasks.is_empty()));
        assert!(process.thread_count().is_some_and(|count| count >= 1));
    }

    #[cfg(windows)]
    {
        assert!(process.tasks().is_some_and(|tasks| !tasks.is_empty()));
        assert!(process.priority().is_some());
        assert!(process.nice().is_some());
        assert!(process.affinity().is_some());
        assert!(process.io().is_some());
        assert!(process.open_files_list().is_some());
        assert!(process.security_context().is_some());
        assert!(process.thread_count().is_some_and(|count| count >= 1));
        assert!(
            process
                .supplementary_groups()
                .is_some_and(|groups| !groups.is_empty())
        );
    }
}

#[cfg(feature = "disk")]
#[test]
fn disk_details_do_not_panic() {
    let disks = sinf::disk::Disks::new_with_refreshed_list().unwrap();
    for disk in &disks {
        let _ = disk.health();
        let _ = disk.inodes();
        let _ = disk.mount_options();
        #[cfg(any(target_os = "linux", target_os = "android", windows))]
        assert!(disk.io().is_some());
        #[cfg(not(any(target_os = "linux", target_os = "android", windows)))]
        let _ = disk.io();
        let _ = disk.partitions();
    }
    let _ = disks.partitions();

    #[cfg(windows)]
    {
        assert!(!disks.is_empty());
        assert!(!disks.partitions().is_empty());
    }
}

#[cfg(feature = "network")]
#[test]
fn network_details_do_not_panic() {
    let networks = sinf::network::Networks::new_with_refreshed_list().unwrap();
    let _ = networks.routes();
    let _ = networks.dns_servers();
    let _ = networks.connections();
    let _ = networks.neighbors();
    for data in networks.values() {
        let _ = data.wireless();
        let _ = data.duplex();
        let _ = data.carrier();
        let _ = data.carrier_changes();
        let _ = data.rx_dropped();
        let _ = data.tx_dropped();
    }
}

#[cfg(all(feature = "system", windows))]
#[test]
fn windows_open_files_list_includes_held_file() {
    let file = tempfile::NamedTempFile::new().unwrap();
    let expected = file.path().canonicalize().unwrap();
    let system = sinf::system::System::new_all().unwrap();
    let process = system
        .process(sinf::system::get_current_pid().unwrap())
        .unwrap();
    let files = process.open_files_list().expect("open files list");
    assert!(
        files
            .iter()
            .any(|path| path.canonicalize().ok().as_ref() == Some(&expected)),
        "held file {expected:?} not found in {files:?}"
    );
}

#[cfg(all(feature = "system", windows))]
#[test]
fn windows_network_usage_counts_tcp_sockets() {
    use std::io::{Read, Write};

    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let mut client = std::net::TcpStream::connect(address).unwrap();
    let (mut server, _) = listener.accept().unwrap();
    client.write_all(b"ping").unwrap();
    let mut buffer = [0u8; 4];
    server.read_exact(&mut buffer).unwrap();

    let system = sinf::system::System::new_all().unwrap();
    let process = system
        .process(sinf::system::get_current_pid().unwrap())
        .unwrap();
    let usage = process.network_usage().expect("TCP usage");
    assert!(usage.tcp_sockets >= 2);
}
