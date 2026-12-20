use crate::hardware::{Battery, PowerSupply, PowerSupplyKind};
use crate::sys::ffi::power::{self, RawPowerSource};

fn classify(source: &RawPowerSource) -> PowerSupplyKind {
    if source
        .source_type
        .as_deref()
        .is_some_and(|kind| kind.eq_ignore_ascii_case("UPS"))
    {
        return PowerSupplyKind::Ups;
    }
    if source
        .source_type
        .as_deref()
        .is_some_and(|kind| kind.to_ascii_lowercase().contains("battery"))
    {
        return PowerSupplyKind::Battery;
    }
    if source
        .transport_type
        .as_deref()
        .is_some_and(|transport| transport.eq_ignore_ascii_case("USB"))
    {
        return PowerSupplyKind::Usb;
    }
    if source.name.to_ascii_lowercase().contains("ac")
        || source
            .source_state
            .as_deref()
            .is_some_and(|state| state.eq_ignore_ascii_case("AC Power"))
    {
        return PowerSupplyKind::Mains;
    }
    match source.source_type.as_deref() {
        Some(kind) if !kind.is_empty() => PowerSupplyKind::Other(kind.to_owned()),
        _ => PowerSupplyKind::Unknown,
    }
}

fn status(source: &RawPowerSource) -> Option<String> {
    if source.is_charging == Some(true) {
        Some("Charging".to_owned())
    } else if source.is_charged == Some(true) {
        Some("Full".to_owned())
    } else {
        match source.source_state.as_deref() {
            Some("Battery Power") => Some("Discharging".to_owned()),
            Some("AC Power") => Some("Not charging".to_owned()),
            Some("Off Line") => Some("Unknown".to_owned()),
            _ => None,
        }
    }
}

fn capacity(source: &RawPowerSource) -> Option<f32> {
    let current = source.current_capacity?;
    let max = source.max_capacity?;
    if max <= 0 || current < 0 {
        return None;
    }
    Some((current as f32 / max as f32 * 100.0).clamp(0.0, 100.0))
}

fn voltage_uv(source: &RawPowerSource) -> Option<u64> {
    source
        .voltage_mv
        .filter(|value| *value > 0)
        .and_then(|value| u64::try_from(value).ok())
        .map(|value| value.saturating_mul(1_000))
}

fn current_ua(source: &RawPowerSource) -> Option<u64> {
    source
        .current_ma
        .filter(|value| *value != 0)
        .map(|value| value.unsigned_abs().saturating_mul(1_000))
}

fn power_draw_uw(source: &RawPowerSource) -> Option<u64> {
    let voltage = u64::try_from(source.voltage_mv.filter(|value| *value > 0)?).ok()?;
    let current = source.current_ma?.unsigned_abs();
    Some(voltage.saturating_mul(current))
}

fn minutes_to_seconds(minutes: Option<i64>) -> Option<u64> {
    minutes
        .filter(|value| *value > 0)
        .and_then(|value| u64::try_from(value).ok())
        .map(|value| value.saturating_mul(60))
}

fn to_power_supply(source: &RawPowerSource) -> PowerSupply {
    let kind = classify(source);
    PowerSupply {
        name: source.name.clone(),
        kind,
        status: status(source),
        online: None,
        present: source.is_present,
        capacity: capacity(source),
        capacity_level: None,
        energy_now: None,
        energy_full: None,
        energy_design: None,
        charge_now: None,
        charge_full: None,
        charge_design: None,
        power_draw: power_draw_uw(source),
        voltage: voltage_uv(source),
        current: current_ua(source),
        time_to_empty_seconds: minutes_to_seconds(source.time_to_empty_minutes),
        time_to_full_seconds: minutes_to_seconds(source.time_to_full_minutes),
        cycle_count: None,
        health: source.health.clone(),
        manufacturer: None,
        model: None,
        serial: source.serial.clone(),
        technology: None,
        scope: Some("System".to_owned()),
        temperature_celsius: source.temperature_c.map(|value| value as f32),
    }
}

fn to_battery(supply: &PowerSupply) -> Battery {
    Battery {
        name: supply.name.clone(),
        status: supply.status.clone(),
        capacity: supply.capacity,
        energy_now: None,
        energy_full: None,
        power_draw: supply.power_draw,
        voltage: supply.voltage,
        cycle_count: None,
        health: supply.health.clone(),
        manufacturer: None,
        model: None,
        serial: supply.serial.clone(),
        technology: None,
    }
}

pub(crate) fn load() -> (Vec<Battery>, Vec<PowerSupply>) {
    let Some(raw) = power::power_sources() else {
        return (Vec::new(), Vec::new());
    };

    let mut batteries = Vec::new();
    let mut power_supplies = Vec::new();
    for source in &raw.sources {
        let supply = to_power_supply(source);
        if supply.kind == PowerSupplyKind::Battery {
            batteries.push(to_battery(&supply));
        }
        power_supplies.push(supply);
    }

    if raw.providing_type.as_deref() == Some("AC Power") {
        power_supplies.push(PowerSupply {
            name: "AC Power".to_owned(),
            kind: PowerSupplyKind::Mains,
            status: None,
            online: Some(true),
            present: Some(true),
            capacity: None,
            capacity_level: None,
            energy_now: None,
            energy_full: None,
            energy_design: None,
            charge_now: None,
            charge_full: None,
            charge_design: None,
            power_draw: None,
            voltage: None,
            current: None,
            time_to_empty_seconds: None,
            time_to_full_seconds: None,
            cycle_count: None,
            health: None,
            manufacturer: None,
            model: None,
            serial: None,
            technology: None,
            scope: Some("System".to_owned()),
            temperature_celsius: None,
        });
    }

    (batteries, power_supplies)
}
