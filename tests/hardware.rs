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

#[cfg(target_os = "macos")]
#[test]
fn macos_power_supplies_are_well_formed() {
    let Some(hardware) = common::skip_unsupported(Hardware::new()) else {
        return;
    };
    for supply in &hardware.power_supplies {
        assert!(!supply.name.is_empty());
        if let Some(capacity) = supply.capacity {
            assert!((0.0..=100.0).contains(&capacity));
        }
        if let Some(power_draw) = supply.power_draw {
            assert!(power_draw > 0);
        }
    }
    for battery in &hardware.batteries {
        assert!(!battery.name.is_empty());
        assert!(
            hardware.power_supplies.iter().any(
                |supply| supply.kind == PowerSupplyKind::Battery && supply.name == battery.name
            )
        );
    }
}

#[cfg(all(target_os = "macos", feature = "component"))]
#[test]
fn macos_temperature_sensors_are_well_formed() {
    let Some(hardware) = common::skip_unsupported(Hardware::new()) else {
        return;
    };
    for sensor in &hardware.sensors {
        assert_eq!(
            sensor.kind,
            sinf::hardware::SensorKind::Temperature,
            "unexpected sensor kind"
        );
        assert!(!sensor.id.is_empty());
        assert!(!sensor.label.is_empty());
        assert!(sensor.value.is_finite());
    }
}

#[cfg(target_os = "macos")]
#[test]
fn macos_selective_hardware_sections() {
    use sinf::hardware::HardwareRefreshKind;

    let Some(power) = common::skip_unsupported(Hardware::new_with_specifics(
        HardwareRefreshKind::nothing().with_power_supplies(),
    )) else {
        return;
    };
    assert!(power.sensors.is_empty());

    let Some(sensors) = common::skip_unsupported(Hardware::new_with_specifics(
        HardwareRefreshKind::nothing().with_sensors(),
    )) else {
        return;
    };
    assert!(sensors.power_supplies.is_empty());
    assert!(sensors.batteries.is_empty());
}
