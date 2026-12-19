use std::collections::HashMap;
use std::ffi::{OsStr, OsString};
use std::fs;

use super::sysfs::refresh_networks_list_from_sysfs;

#[test]
fn refresh_networks_list_add_interface() {
    let sys_net_dir = tempfile::tempdir().expect("failed to create temporary directory");

    fs::create_dir(sys_net_dir.path().join("itf1")).expect("failed to create subdirectory");

    let mut interfaces = HashMap::new();

    refresh_networks_list_from_sysfs(&mut interfaces, false, sys_net_dir.path());
    assert_eq!(interfaces.keys().collect::<Vec<_>>(), ["itf1"]);

    fs::create_dir(sys_net_dir.path().join("itf2")).expect("failed to create subdirectory");

    refresh_networks_list_from_sysfs(&mut interfaces, false, sys_net_dir.path());
    let mut itf_names: Vec<OsString> = interfaces.keys().map(|name| name.to_owned()).collect();
    itf_names.sort();
    assert_eq!(itf_names, ["itf1", "itf2"]);
}

#[test]
fn refresh_networks_list_remove_interface() {
    let sys_net_dir = tempfile::tempdir().expect("failed to create temporary directory");

    let itf1_dir = sys_net_dir.path().join("itf1");
    let itf2_dir = sys_net_dir.path().join("itf2");
    fs::create_dir(&itf1_dir).expect("failed to create subdirectory");
    fs::create_dir(itf2_dir).expect("failed to create subdirectory");

    let mut interfaces = HashMap::new();

    refresh_networks_list_from_sysfs(&mut interfaces, false, sys_net_dir.path());
    let mut itf_names: Vec<OsString> = interfaces.keys().map(|name| name.to_owned()).collect();
    itf_names.sort();
    assert_eq!(itf_names, ["itf1", "itf2"]);

    fs::remove_dir(&itf1_dir).expect("failed to remove subdirectory");

    refresh_networks_list_from_sysfs(&mut interfaces, true, sys_net_dir.path());
    assert_eq!(interfaces.keys().collect::<Vec<_>>(), ["itf2"]);
}

#[test]
fn refresh_networks_list_with_multiple_interfaces() {
    let dir = tempfile::tempdir().expect("failed to create temporary directory");

    for (name, rx) in [
        ("if_a", "100"),
        ("if_b", "1234567890123"),
        ("if_c", "9876543210987"),
        ("if_d", "18446744073709551615"),
    ] {
        let stats = dir.path().join(name).join("statistics");

        fs::create_dir_all(&stats).expect("failed to create statistics dir");

        for file in &[
            "rx_bytes",
            "tx_bytes",
            "rx_packets",
            "tx_packets",
            "rx_errors",
            "tx_errors",
        ] {
            fs::write(stats.join(file), rx).expect("failed to write stats");
        }

        fs::write(dir.path().join(name).join("mtu"), "1500").expect("failed to write mtu");
        fs::write(dir.path().join(name).join("operstate"), "up\n")
            .expect("failed to write operstate");
    }

    let mut interfaces = HashMap::new();

    refresh_networks_list_from_sysfs(&mut interfaces, false, dir.path());
    refresh_networks_list_from_sysfs(&mut interfaces, false, dir.path());

    assert_eq!(
        interfaces.get(OsStr::new("if_a")).unwrap().total_received(),
        100
    );
    assert_eq!(
        interfaces.get(OsStr::new("if_b")).unwrap().total_received(),
        1_234_567_890_123
    );
    assert_eq!(
        interfaces.get(OsStr::new("if_c")).unwrap().total_received(),
        9_876_543_210_987
    );
    assert_eq!(
        interfaces.get(OsStr::new("if_d")).unwrap().total_received(),
        u64::MAX
    );

    for name in ["if_a", "if_b", "if_c", "if_d"] {
        let interface = interfaces.get(OsStr::new(name)).unwrap();
        assert_eq!(interface.mtu(), 1500, "{name}: mtu");
    }
}

#[test]
fn refresh_networks_reads_link_details() {
    let dir = tempfile::tempdir().expect("failed to create temporary directory");
    let iface = dir.path().join("eth0");
    let stats = iface.join("statistics");
    fs::create_dir_all(&stats).expect("failed to create statistics dir");

    fs::write(stats.join("rx_bytes"), "1000").expect("failed to write rx_bytes");
    fs::write(iface.join("mtu"), "1500").expect("failed to write mtu");
    fs::write(iface.join("operstate"), "up\n").expect("failed to write operstate");
    fs::write(iface.join("duplex"), "full\n").expect("failed to write duplex");
    fs::write(iface.join("carrier"), "1\n").expect("failed to write carrier");
    fs::write(iface.join("carrier_changes"), "7\n").expect("failed to write carrier_changes");
    fs::write(stats.join("rx_dropped"), "1").expect("failed to write rx_dropped");
    fs::write(stats.join("tx_dropped"), "2").expect("failed to write tx_dropped");
    fs::write(stats.join("rx_multicast"), "3").expect("failed to write rx_multicast");
    fs::write(stats.join("tx_multicast"), "4").expect("failed to write tx_multicast");
    fs::write(stats.join("collisions"), "5").expect("failed to write collisions");
    fs::write(stats.join("rx_fifo_errors"), "6").expect("failed to write rx_fifo_errors");
    fs::write(stats.join("tx_fifo_errors"), "7").expect("failed to write tx_fifo_errors");

    let mut interfaces = HashMap::new();
    refresh_networks_list_from_sysfs(&mut interfaces, false, dir.path());
    refresh_networks_list_from_sysfs(&mut interfaces, false, dir.path());

    let interface = interfaces
        .get(OsStr::new("eth0"))
        .expect("missing interface");
    assert_eq!(interface.duplex(), Some(crate::LinkDuplex::Full));
    assert_eq!(interface.carrier(), Some(true));
    assert_eq!(interface.carrier_changes(), Some(7));
    assert_eq!(interface.rx_dropped(), 1);
    assert_eq!(interface.tx_dropped(), 2);
    assert_eq!(interface.rx_multicast(), 3);
    assert_eq!(interface.tx_multicast(), 4);
    assert_eq!(interface.collisions(), 5);
    assert_eq!(interface.rx_fifo_errors(), 6);
    assert_eq!(interface.tx_fifo_errors(), 7);
}

#[test]
fn refresh_networks_link_details_missing_or_unknown() {
    let dir = tempfile::tempdir().expect("failed to create temporary directory");
    let iface = dir.path().join("eth1");
    let stats = iface.join("statistics");
    fs::create_dir_all(&stats).expect("failed to create statistics dir");

    fs::write(iface.join("duplex"), "unknown\n").expect("failed to write duplex");
    fs::write(iface.join("carrier"), "0\n").expect("failed to write carrier");

    let mut interfaces = HashMap::new();
    refresh_networks_list_from_sysfs(&mut interfaces, false, dir.path());

    let interface = interfaces
        .get(OsStr::new("eth1"))
        .expect("missing interface");
    assert_eq!(interface.duplex(), None);
    assert_eq!(interface.carrier(), Some(false));
    assert_eq!(interface.carrier_changes(), None);
    assert_eq!(interface.rx_dropped(), 0);
    assert_eq!(interface.tx_dropped(), 0);
    assert_eq!(interface.rx_multicast(), 0);
    assert_eq!(interface.tx_multicast(), 0);
    assert_eq!(interface.collisions(), 0);
    assert_eq!(interface.rx_fifo_errors(), 0);
    assert_eq!(interface.tx_fifo_errors(), 0);
}

#[test]
fn refresh_networks_duplex_half() {
    let dir = tempfile::tempdir().expect("failed to create temporary directory");
    let iface = dir.path().join("eth2");
    fs::create_dir_all(&iface).expect("failed to create interface dir");
    fs::write(iface.join("duplex"), "half\n").expect("failed to write duplex");

    let mut interfaces = HashMap::new();
    refresh_networks_list_from_sysfs(&mut interfaces, false, dir.path());

    let interface = interfaces
        .get(OsStr::new("eth2"))
        .expect("missing interface");
    assert_eq!(interface.duplex(), Some(crate::LinkDuplex::Half));
}
