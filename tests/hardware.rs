#![cfg(feature = "hardware")]

use sinf::hardware::{Hardware, PowerSupplyKind};

mod common;

#[test]
fn hardware_inventory() {
    let Some(hardware) = common::skip_unsupported(Hardware::new()) else {
        return;
    };
    let _ = hardware.bios;
    let _ = hardware.board;
    let _ = hardware.chassis;
    let _ = hardware.memory_devices.len();
    let _ = hardware.network_devices.len();
    let _ = hardware.pci_devices.len();
    let _ = hardware.usb_devices.len();
    let _ = hardware.batteries.len();
    let _ = hardware.power_supplies.len();
    for battery in &hardware.batteries {
        assert!(
            hardware.power_supplies.iter().any(
                |supply| supply.kind == PowerSupplyKind::Battery && supply.name == battery.name
            )
        );
    }
    let _ = hardware.sensors.len();
    let _ = hardware.displays.len();
    let _ = hardware.storage_devices.len();
}

#[test]
fn hardware_refresh() {
    let Some(mut hardware) = common::skip_unsupported(Hardware::new()) else {
        return;
    };
    hardware.refresh();
    let _ = hardware.network_devices.len();
    let _ = hardware.pci_devices.len();
    let _ = hardware.power_supplies.len();
}
