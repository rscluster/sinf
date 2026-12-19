use crate::hardware::{Sensor, SensorKind};
use crate::sys::component::current_temperature;

pub(super) fn load() -> Vec<Sensor> {
    let Some(value) = current_temperature() else {
        return Vec::new();
    };
    vec![Sensor {
        id: "acpi-thermal-zone-0".to_owned(),
        device: "ACPI".to_owned(),
        label: "Thermal Zone".to_owned(),
        kind: SensorKind::Temperature,
        value,
        min: None,
        max: None,
        critical: None,
        alarm: None,
    }]
}
