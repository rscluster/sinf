use crate::Error;
use crate::hardware::{Hardware, HardwareRefreshKind, Sensor};

mod power;

#[cfg(feature = "component")]
fn temperature_sensors() -> Vec<Sensor> {
    let Ok(components) = crate::component::Components::new_with_refreshed_list() else {
        return Vec::new();
    };
    components
        .iter()
        .filter_map(|component| {
            let value = component.temperature()?;
            let label = component.label().to_owned();
            let id = component.id().map_or_else(|| label.clone(), str::to_owned);
            Some(Sensor {
                id,
                device: label.clone(),
                label,
                kind: crate::hardware::SensorKind::Temperature,
                value,
                min: None,
                max: component.max(),
                critical: component.critical(),
                alarm: None,
            })
        })
        .collect()
}

#[cfg(not(feature = "component"))]
fn temperature_sensors() -> Vec<Sensor> {
    Vec::new()
}

pub(crate) fn load_specifics(kind: HardwareRefreshKind) -> Result<Hardware, Error> {
    let (batteries, power_supplies) = if kind.power_supplies() {
        power::load()
    } else {
        (Vec::new(), Vec::new())
    };
    let sensors = if kind.sensors() {
        temperature_sensors()
    } else {
        Vec::new()
    };
    Ok(Hardware {
        bios: None,
        board: None,
        chassis: None,
        memory_devices: Vec::new(),
        network_devices: Vec::new(),
        pci_devices: Vec::new(),
        usb_devices: Vec::new(),
        batteries,
        power_supplies,
        sensors,
        displays: Vec::new(),
        storage_devices: Vec::new(),
    })
}

pub(crate) fn load() -> Result<Hardware, Error> {
    load_specifics(HardwareRefreshKind::everything())
}
