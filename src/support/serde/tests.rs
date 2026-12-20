use std::collections::BTreeSet;

#[allow(dead_code)]
fn keys(value: &serde_json::Value) -> BTreeSet<&str> {
    match value {
        serde_json::Value::Object(map) => map.keys().map(String::as_str).collect(),
        other => panic!("expected an object, found `{other:?}`"),
    }
}

#[allow(dead_code)]
fn assert_keys(value: &serde_json::Value, expected: &[&str]) {
    let actual = keys(value);
    let expected = expected.iter().copied().collect::<BTreeSet<_>>();
    assert_eq!(actual, expected, "unexpected JSON object keys");
}

#[test]
#[cfg(feature = "system")]
fn test_serde_pid_is_a_number() {
    let value = serde_json::to_value(crate::Pid::from(42)).expect("failed to serialize `Pid`");
    assert_eq!(value, serde_json::json!(42));
}

#[test]
#[cfg(feature = "disk")]
fn test_serde_disk_schema() {
    let disk = crate::Disk {
        inner: crate::DiskInner::default(),
    };
    let value = serde_json::to_value(&disk).expect("failed to serialize `Disk`");
    assert_keys(
        &value,
        &[
            "kind",
            "id",
            "name",
            "file_system",
            "mount_point",
            "total_space",
            "available_space",
            "is_removable",
            "is_read_only",
            "usage",
        ],
    );
}

#[test]
#[cfg(feature = "network")]
fn test_serde_networks_is_a_map() {
    let Ok(networks) = crate::Networks::new() else {
        return;
    };
    let value = serde_json::to_value(&networks).expect("failed to serialize `Networks`");
    assert!(matches!(value, serde_json::Value::Object(_)));
}

#[test]
#[cfg(feature = "network")]
fn test_serde_network_data_schema() {
    let Ok(networks) = crate::Networks::new_with_refreshed_list() else {
        return;
    };
    let Some(data) = networks.iter().next().map(|(_, data)| data) else {
        return;
    };
    let value = serde_json::to_value(data).expect("failed to serialize `NetworkData`");
    assert_keys(
        &value,
        &[
            "received",
            "total_received",
            "transmitted",
            "total_transmitted",
            "packets_received",
            "total_packets_received",
            "packets_transmitted",
            "total_packets_transmitted",
            "errors_on_received",
            "total_errors_on_received",
            "errors_on_transmitted",
            "total_errors_on_transmitted",
            "mac_address",
            "ip_networks",
            "mtu",
            "transmit_link_speed",
            "receive_link_speed",
            "operational_state",
            "duplex",
            "carrier",
            "carrier_changes",
            "rx_dropped",
            "tx_dropped",
            "rx_multicast",
            "tx_multicast",
            "collisions",
            "rx_fifo_errors",
            "tx_fifo_errors",
        ],
    );
}

#[test]
#[cfg(feature = "system")]
fn test_serde_system_schema() {
    let Ok(system) = crate::System::new() else {
        return;
    };
    let value = serde_json::to_value(&system).expect("failed to serialize `System`");
    assert_keys(
        &value,
        &[
            "global_cpu_usage",
            "cpus",
            "physical_core_count",
            "total_memory",
            "free_memory",
            "available_memory",
            "used_memory",
            "total_swap",
            "free_swap",
            "used_swap",
            "uptime",
            "boot_time",
            "load_average",
            "name",
            "kernel_version",
            "os_version",
            "long_os_version",
            "distribution_id",
            "distribution_id_like",
            "kernel_long_version",
            "host_name",
            "cpu_arch",
            "open_files_limit",
            "cgroup_limits",
            "cgroup_details",
            "virtualization",
        ],
    );
}

#[test]
#[cfg(feature = "system")]
fn test_serde_process_schema() {
    let Ok(mut system) = crate::System::new() else {
        return;
    };
    system.refresh_processes(crate::ProcessesToUpdate::All, false);
    let Some(process) = system.processes().values().next() else {
        return;
    };
    let value = serde_json::to_value(process).expect("failed to serialize `Process`");
    let mut expected = vec![
        "name",
        "cmd",
        "exe",
        "pid",
        "cgroup_limits",
        "environ",
        "cwd",
        "root",
        "memory",
        "virtual_memory",
        "parent",
        "status",
        "start_time",
        "run_time",
        "cpu_usage",
        "accumulated_cpu_time",
        "disk_usage",
        "user_id",
        "effective_user_id",
        "group_id",
        "effective_group_id",
        "session_id",
        "tasks",
        "thread_kind",
        "exists",
        "open_files",
        "open_files_limit",
        "limits",
        "capabilities",
        "seccomp_mode",
        "no_new_privs",
        "oom_score",
        "oom_score_adj",
        "supplementary_groups",
        "thread_count",
        "cgroup_path",
        "cgroup",
    ];
    #[cfg(feature = "gpu")]
    expected.extend(["gpu_usage", "gpu_memory"]);
    assert_keys(&value, &expected);
}

#[test]
#[cfg(feature = "hardware")]
fn test_serde_hardware_schema_and_round_trip() {
    let hardware = crate::hardware::Hardware {
        bios: None,
        board: None,
        chassis: None,
        memory_devices: Vec::new(),
        network_devices: Vec::new(),
        pci_devices: Vec::new(),
        usb_devices: Vec::new(),
        batteries: Vec::new(),
        power_supplies: Vec::new(),
        sensors: Vec::new(),
        displays: Vec::new(),
        storage_devices: Vec::new(),
    };
    let value = serde_json::to_value(&hardware).expect("failed to serialize `Hardware`");
    assert_keys(
        &value,
        &[
            "bios",
            "board",
            "chassis",
            "memory_devices",
            "network_devices",
            "pci_devices",
            "usb_devices",
            "batteries",
            "power_supplies",
            "sensors",
            "displays",
            "storage_devices",
        ],
    );
    round_trip(hardware);
}

#[test]
#[cfg(feature = "system")]
fn test_serde_cgroup_limits_round_trip() {
    round_trip(crate::CGroupLimits {
        total_memory: 1024,
        free_memory: 512,
        free_swap: 256,
        rss: 128,
    });
}

#[test]
#[cfg(feature = "system")]
fn test_serde_load_average_round_trip() {
    round_trip(crate::LoadAvg {
        one: 0.5,
        five: 0.25,
        fifteen: 0.125,
    });
}

#[test]
#[cfg(feature = "system")]
fn test_serde_kill_error_round_trip() {
    round_trip(crate::KillError::SignalDoesNotExist);
    round_trip(crate::KillError::FailedToSendSignal);
}

#[test]
#[cfg(any(feature = "disk", feature = "system"))]
fn test_serde_disk_usage_round_trip() {
    round_trip(crate::DiskUsage {
        total_written_bytes: 4096,
        written_bytes: 1024,
        total_read_bytes: 2048,
        read_bytes: 512,
    });
}

#[test]
#[cfg(feature = "network")]
fn test_serde_interface_operational_state_round_trip() {
    use crate::InterfaceOperationalState;

    for state in [
        InterfaceOperationalState::Up,
        InterfaceOperationalState::Down,
        InterfaceOperationalState::Testing,
        InterfaceOperationalState::Unknown,
        InterfaceOperationalState::Dormant,
        InterfaceOperationalState::NotPresent,
        InterfaceOperationalState::LowerLayerDown,
        InterfaceOperationalState::Other,
    ] {
        round_trip(state);
    }
}

#[test]
#[cfg(feature = "user")]
fn test_serde_user_ids_serialize_as_strings() {
    let Ok(users) = crate::Users::new_with_refreshed_list() else {
        return;
    };
    let Some(user) = users.iter().next() else {
        return;
    };
    assert!(
        serde_json::to_value(user.id())
            .expect("failed to serialize `Uid`")
            .is_string()
    );
    if let Some(group_id) = user.group_id() {
        assert!(
            serde_json::to_value(group_id)
                .expect("failed to serialize `Gid`")
                .is_string()
        );
    }
}

#[test]
fn test_serde_error_shapes() {
    let unsupported = serde_json::to_value(crate::Error::Unsupported).unwrap();
    assert_eq!(unsupported, serde_json::json!("Unsupported"));

    let io = serde_json::to_value(crate::Error::Io(std::io::Error::other("boom"))).unwrap();
    assert!(matches!(io, serde_json::Value::Object(ref map) if map.contains_key("Io")));

    let other = serde_json::to_value(crate::Error::from("boom")).unwrap();
    assert!(matches!(other, serde_json::Value::Object(ref map) if map.contains_key("Other")));
}

#[test]
#[cfg(feature = "system")]
fn test_serde_process_name() {
    let Ok(mut s) = crate::System::new() else {
        return;
    };
    s.refresh_processes_specifics(
        crate::ProcessesToUpdate::All,
        false,
        crate::ProcessRefreshKind::nothing(),
    );

    if s.processes().is_empty() {
        let apple_sandbox = cfg!(all(
            feature = "apple-sandbox",
            any(target_os = "macos", target_os = "ios")
        ));
        if apple_sandbox {
            return;
        }
        panic!("no processes?");
    }

    for p in s.processes().values() {
        let values = match serde_json::to_value(p) {
            Ok(serde_json::Value::Object(values)) => values,
            other => panic!("expected object, found `{other:?}`"),
        };
        match values.get("name") {
            Some(serde_json::Value::String(_)) => {}
            value => panic!("expected a string, found `{value:?}`"),
        }
    }
}

#[test]
#[cfg(feature = "network")]
fn test_serde_mac_address() {
    let m = crate::MacAddr([0x12, 0x34, 0x56, 0x78, 0x9A, 0xBC]);

    let value = match serde_json::to_value(m) {
        Ok(serde_json::Value::String(value)) => value,
        other => panic!("expected string, found `{other:?}`"),
    };
    assert_eq!(value, "12:34:56:78:9a:bc");
}

#[test]
#[cfg(feature = "disk")]
fn test_serde_disk_file_system() {
    let mut disk = crate::Disk {
        inner: crate::DiskInner::default(),
    };
    disk.inner.file_system = "ZFS".into();

    let obj = match serde_json::to_value(disk) {
        Ok(serde_json::Value::Object(obj)) => obj,
        other => panic!("expected object, found `{other:?}`"),
    };
    assert_eq!(
        obj.get("file_system"),
        Some(&serde_json::Value::String("ZFS".to_string()))
    );
}

/// Verifies that `serde` serialization followed by deserialization yields the same data.
#[allow(dead_code)]
fn round_trip<T>(value: T)
where
    T: serde::Serialize + serde::de::DeserializeOwned + PartialEq + std::fmt::Debug,
{
    let json = serde_json::to_string(&value)
        .unwrap_or_else(|e| panic!("failed to serialize `{value:?}`: {e}"));
    let back: T = serde_json::from_str(&json)
        .unwrap_or_else(|e| panic!("failed to deserialize `{value:?}` from `{json}`: {e}"));
    assert_eq!(back, value, "round-trip mismatch (JSON: `{json}`)");
}

#[test]
#[cfg(feature = "disk")]
fn test_serde_round_trip_disk_kind() {
    use crate::DiskKind;

    for kind in [
        DiskKind::HDD,
        DiskKind::SSD,
        DiskKind::External,
        DiskKind::Network,
        DiskKind::DiskImage,
        DiskKind::Unknown(-1),
        DiskKind::Unknown(0),
        DiskKind::Unknown(isize::MIN),
        DiskKind::Unknown(isize::MAX),
    ] {
        // This `match` makes the test fail to compile when the enum changes, forcing an update.
        match kind {
            DiskKind::HDD
            | DiskKind::SSD
            | DiskKind::External
            | DiskKind::Network
            | DiskKind::DiskImage
            | DiskKind::Unknown(_) => {}
        }
        round_trip(kind);
    }
}

#[test]
#[cfg(feature = "system")]
fn test_serde_round_trip_signal() {
    use crate::Signal;

    for signal in [
        Signal::Hangup,
        Signal::Interrupt,
        Signal::Quit,
        Signal::Illegal,
        Signal::Trap,
        Signal::Abort,
        Signal::IOT,
        Signal::Bus,
        Signal::FloatingPointException,
        Signal::Kill,
        Signal::User1,
        Signal::Segv,
        Signal::User2,
        Signal::Pipe,
        Signal::Alarm,
        Signal::Term,
        Signal::Child,
        Signal::Continue,
        Signal::Stop,
        Signal::TSTP,
        Signal::TTIN,
        Signal::TTOU,
        Signal::Urgent,
        Signal::XCPU,
        Signal::XFSZ,
        Signal::VirtualAlarm,
        Signal::Profiling,
        Signal::Winch,
        Signal::IO,
        Signal::Poll,
        Signal::Power,
        Signal::Sys,
    ] {
        // This `match` makes the test fail to compile when the enum changes, forcing an update.
        match signal {
            Signal::Hangup
            | Signal::Interrupt
            | Signal::Quit
            | Signal::Illegal
            | Signal::Trap
            | Signal::Abort
            | Signal::IOT
            | Signal::Bus
            | Signal::FloatingPointException
            | Signal::Kill
            | Signal::User1
            | Signal::Segv
            | Signal::User2
            | Signal::Pipe
            | Signal::Alarm
            | Signal::Term
            | Signal::Child
            | Signal::Continue
            | Signal::Stop
            | Signal::TSTP
            | Signal::TTIN
            | Signal::TTOU
            | Signal::Urgent
            | Signal::XCPU
            | Signal::XFSZ
            | Signal::VirtualAlarm
            | Signal::Profiling
            | Signal::Winch
            | Signal::IO
            | Signal::Poll
            | Signal::Power
            | Signal::Sys => {}
        }
        round_trip(signal);
    }
}

#[test]
#[cfg(feature = "system")]
fn test_serde_round_trip_process_status() {
    use crate::ProcessStatus;

    for status in [
        ProcessStatus::Idle,
        ProcessStatus::Run,
        ProcessStatus::Sleep,
        ProcessStatus::Stop,
        ProcessStatus::Zombie,
        ProcessStatus::Tracing,
        ProcessStatus::Dead,
        ProcessStatus::Wakekill,
        ProcessStatus::Waking,
        ProcessStatus::Parked,
        ProcessStatus::LockBlocked,
        ProcessStatus::UninterruptibleDiskSleep,
        ProcessStatus::Suspended,
        // Further cases are unnecessary; the variant can hold any integer.
        ProcessStatus::Unknown(42),
    ] {
        // This `match` makes the test fail to compile when the enum changes, forcing an update.
        match status {
            ProcessStatus::Idle
            | ProcessStatus::Run
            | ProcessStatus::Sleep
            | ProcessStatus::Stop
            | ProcessStatus::Zombie
            | ProcessStatus::Tracing
            | ProcessStatus::Dead
            | ProcessStatus::Wakekill
            | ProcessStatus::Waking
            | ProcessStatus::Parked
            | ProcessStatus::LockBlocked
            | ProcessStatus::UninterruptibleDiskSleep
            | ProcessStatus::Suspended
            | ProcessStatus::Unknown(_) => {}
        }
        round_trip(status);
    }
}

#[test]
#[cfg(feature = "system")]
fn test_serde_round_trip_thread_kind() {
    use crate::ThreadKind;

    for kind in [ThreadKind::Kernel, ThreadKind::Userland] {
        // This `match` makes the test fail to compile when the enum changes, forcing an update.
        match kind {
            ThreadKind::Kernel | ThreadKind::Userland => {}
        }
        round_trip(kind);
    }
}

#[test]
#[cfg(feature = "network")]
fn test_serde_round_trip_mac_addr() {
    round_trip(crate::MacAddr::UNSPECIFIED);
    round_trip(crate::MacAddr([0x12, 0x34, 0x56, 0x78, 0x9A, 0xBC]));
    round_trip(crate::MacAddr([0xFF; 6]));
}

#[test]
#[cfg(feature = "network")]
fn test_serde_deserialize_invalid_mac_addr() {
    for input in [
        r#""""#,
        r#""12:34:56:78:9a""#,
        r#""12:34:56:78:9a:bc:de""#,
        r#""12:34:56:78:9a:zz""#,
        r#""123:34:56:78:9a:bc""#,
        "42",
    ] {
        assert!(
            serde_json::from_str::<crate::MacAddr>(input).is_err(),
            "`{input}` should not deserialize into a `MacAddr`",
        );
    }
}

#[test]
#[cfg(feature = "network")]
fn test_serde_round_trip_ip_network() {
    use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

    for (addr, prefix) in [
        (IpAddr::V4(Ipv4Addr::new(192, 168, 1, 10)), 24),
        (IpAddr::V4(Ipv4Addr::UNSPECIFIED), 0),
        (IpAddr::V4(Ipv4Addr::BROADCAST), 32),
        (IpAddr::V6(Ipv6Addr::LOCALHOST), 128),
        (
            IpAddr::V6(Ipv6Addr::new(
                0xfe80, 0, 0, 0, 0x1234, 0x5678, 0x9abc, 0xdef0,
            )),
            64,
        ),
    ] {
        round_trip(crate::IpNetwork { addr, prefix });
    }
}
