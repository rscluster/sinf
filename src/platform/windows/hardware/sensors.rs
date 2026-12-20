use crate::hardware::{Sensor, SensorKind};
use crate::sys::component::thermal_zone_limits;

pub(super) fn load() -> Vec<Sensor> {
    let Some((value, critical, passive)) = thermal_zone_limits() else {
        return Vec::new();
    };
    vec![Sensor {
        id: "acpi-thermal-zone-0".to_owned(),
        device: "ACPI".to_owned(),
        label: "Thermal Zone".to_owned(),
        kind: SensorKind::Temperature,
        value,
        min: None,
        max: passive,
        critical,
        alarm: None,
    }]
}
