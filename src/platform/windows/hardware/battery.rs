use windows::Win32::System::Power::{
    BATTERY_CHARGING, BATTERY_CRITICAL, BATTERY_DISCHARGING, BATTERY_POWER_ON_LINE,
    GetSystemPowerStatus, SYSTEM_POWER_STATUS,
};

use crate::hardware::{Battery, PowerSupply, PowerSupplyKind};
use crate::sys::ffi::battery::{
    BatteryDevice, SystemBatteryState, battery_devices, system_battery_state,
};

pub(super) fn load() -> (Vec<Battery>, Vec<PowerSupply>) {
    let mut sys_status = SYSTEM_POWER_STATUS::default();
    let sys_ok = unsafe { GetSystemPowerStatus(&mut sys_status) }.is_ok();
    let sys_status = sys_ok.then_some(&sys_status);
    let state = system_battery_state();
    let devices = battery_devices();

    let mut batteries = Vec::new();
    let mut power_supplies = Vec::new();

    let ac_online = sys_status
        .and_then(|status| match status.ACLineStatus {
            0 => Some(false),
            1 => Some(true),
            _ => None,
        })
        .or_else(|| state.and_then(|state| state.ac_online));
    if let Some(online) = ac_online {
        let mut supply = empty_supply("AC", PowerSupplyKind::Mains);
        supply.online = Some(online);
        power_supplies.push(supply);
    }

    let system_present = state.and_then(|state| state.battery_present);
    let sys_battery =
        sys_status.is_some_and(|status| status.BatteryFlag != 128 && status.BatteryFlag != 255);

    if !devices.is_empty() {
        let count = devices.len();
        for (index, device) in devices.iter().enumerate() {
            let fallback_name = if count == 1 {
                "Battery".to_owned()
            } else {
                format!("Battery {}", index + 1)
            };
            let state_for_device = if count == 1 { state.as_ref() } else { None };
            let (battery, supply) =
                build_battery(fallback_name, Some(device), state_for_device, sys_status);
            batteries.push(battery);
            power_supplies.push(supply);
        }
    } else if system_present != Some(false) && (sys_battery || system_present == Some(true)) {
        let (battery, supply) =
            build_battery("Battery".to_owned(), None, state.as_ref(), sys_status);
        batteries.push(battery);
        power_supplies.push(supply);
    }

    (batteries, power_supplies)
}

fn build_battery(
    fallback_name: String,
    device: Option<&BatteryDevice>,
    state: Option<&SystemBatteryState>,
    sys: Option<&SYSTEM_POWER_STATUS>,
) -> (Battery, PowerSupply) {
    let device_name = device.and_then(|device| device.name.clone());
    let name = device_name.clone().unwrap_or(fallback_name);
    let manufacturer = device.and_then(|device| device.manufacturer.clone());
    let serial = device.and_then(|device| device.serial.clone());
    let technology = device.and_then(|device| device.technology.as_deref().map(chemistry_name));

    let capacity_mwh = device
        .and_then(|device| device.capacity_mwh)
        .or_else(|| state.and_then(|state| state.remaining_capacity_mwh));
    let full_mwh = device
        .and_then(|device| device.full_charged_capacity_mwh)
        .or_else(|| state.and_then(|state| state.max_capacity_mwh));
    let design_mwh = device.and_then(|device| device.designed_capacity_mwh);
    let rate_mw = device
        .and_then(|device| device.rate_mw)
        .map(i32::unsigned_abs)
        .or_else(|| state.and_then(|state| state.rate_mw));
    let voltage_mv = device.and_then(|device| device.voltage_mv);

    let sys_percent = sys.and_then(|status| {
        (status.BatteryLifePercent != 255).then_some(f32::from(status.BatteryLifePercent))
    });
    let capacity = capacity_mwh
        .zip(full_mwh)
        .and_then(|(now, full)| {
            (full > 0).then_some((now as f32 / full as f32 * 100.0).clamp(0.0, 100.0))
        })
        .or(sys_percent);

    let power_state = device.and_then(|device| device.power_state);
    let charging = power_state
        .map(|state| state & BATTERY_CHARGING != 0)
        .or_else(|| state.and_then(|state| state.charging))
        .or_else(|| {
            sys.and_then(|status| {
                (status.BatteryFlag != 128 && status.BatteryFlag != 255)
                    .then_some(status.BatteryFlag & 8 != 0)
            })
        });
    let discharging = power_state
        .map(|state| state & BATTERY_DISCHARGING != 0)
        .or_else(|| state.and_then(|state| state.discharging));
    let critical = power_state.map(|state| state & BATTERY_CRITICAL != 0);
    let power_online = power_state
        .map(|state| state & BATTERY_POWER_ON_LINE != 0)
        .or_else(|| state.and_then(|state| state.ac_online));

    let status_text = if charging == Some(true) {
        "Charging"
    } else if discharging == Some(true) {
        "Discharging"
    } else if critical == Some(true) {
        "Critical"
    } else if let Some(status) = sys {
        if status.ACLineStatus == 1 {
            if status.BatteryFlag & 8 != 0 {
                "Charging"
            } else {
                "Full"
            }
        } else if status.BatteryFlag & 4 != 0 {
            "Critical"
        } else if status.BatteryFlag & 2 != 0 {
            "Low"
        } else {
            "Discharging"
        }
    } else if power_online == Some(true) {
        "Full"
    } else {
        "Unknown"
    };

    let capacity_level = sys
        .and_then(|status| {
            if status.BatteryFlag == 128 || status.BatteryFlag == 255 {
                return None;
            }
            if status.BatteryFlag & 4 != 0 {
                Some("Critical")
            } else if status.BatteryFlag & 2 != 0 {
                Some("Low")
            } else if status.BatteryFlag & 1 != 0 {
                Some("High")
            } else {
                None
            }
        })
        .map(str::to_owned);

    let estimated = device
        .and_then(|device| device.estimated_time_seconds)
        .or_else(|| state.and_then(|state| state.estimated_time_seconds));
    let sys_lifetime = sys.and_then(|status| {
        (status.BatteryLifeTime != u32::MAX).then_some(u64::from(status.BatteryLifeTime))
    });
    let (time_to_empty_seconds, time_to_full_seconds) = if charging == Some(true) {
        (None, estimated)
    } else {
        (estimated.or(sys_lifetime), None)
    };

    let temperature_celsius = device
        .and_then(|device| device.temperature_tenths_kelvin)
        .and_then(tenths_kelvin_to_celsius);

    let energy_now = capacity_mwh.map(|value| u64::from(value) * 1_000);
    let energy_full = full_mwh.map(|value| u64::from(value) * 1_000);
    let energy_design = design_mwh.map(|value| u64::from(value) * 1_000);
    let power_draw = rate_mw.map(|value| u64::from(value) * 1_000);
    let voltage = voltage_mv.map(|value| u64::from(value) * 1_000);
    let current = match (rate_mw, voltage_mv) {
        (Some(rate), Some(mv)) if mv > 0 => Some(u64::from(rate) * 1_000_000 / u64::from(mv)),
        _ => None,
    };
    let cycle_count = device.and_then(|device| device.cycle_count);
    let scope = device.map(|device| {
        if device.system_battery {
            "System"
        } else {
            "Device"
        }
        .to_owned()
    });
    let model = device_name;

    let battery = Battery {
        name: name.clone(),
        status: Some(status_text.to_owned()),
        capacity,
        energy_now,
        energy_full,
        power_draw,
        voltage,
        cycle_count,
        health: None,
        manufacturer: manufacturer.clone(),
        model: model.clone(),
        serial: serial.clone(),
        technology: technology.clone(),
    };

    let mut supply = empty_supply(&name, PowerSupplyKind::Battery);
    supply.status = Some(status_text.to_owned());
    supply.online = power_online;
    supply.present = Some(true);
    supply.capacity = capacity;
    supply.capacity_level = capacity_level;
    supply.energy_now = energy_now;
    supply.energy_full = energy_full;
    supply.energy_design = energy_design;
    supply.power_draw = power_draw;
    supply.voltage = voltage;
    supply.current = current;
    supply.time_to_empty_seconds = time_to_empty_seconds;
    supply.time_to_full_seconds = time_to_full_seconds;
    supply.cycle_count = cycle_count;
    supply.manufacturer = manufacturer;
    supply.model = model;
    supply.serial = serial;
    supply.technology = technology;
    supply.scope = scope;
    supply.temperature_celsius = temperature_celsius;

    (battery, supply)
}

fn tenths_kelvin_to_celsius(raw: u32) -> Option<f32> {
    if raw == 0 || raw == u32::MAX {
        return None;
    }
    let celsius = raw as f32 / 10.0 - 273.15;
    ((-50.0..=150.0).contains(&celsius)).then_some(celsius)
}

fn chemistry_name(raw: &str) -> String {
    match raw.trim() {
        "Li-I" | "LION" | "LiON" => "Lithium Ion".to_owned(),
        "LiP" | "LIP" | "LiPo" => "Lithium Polymer".to_owned(),
        "NiMH" => "Nickel-Metal Hydride".to_owned(),
        "NiCd" => "Nickel-Cadmium".to_owned(),
        "PbAc" => "Lead Acid".to_owned(),
        "Alk" => "Alkaline".to_owned(),
        other => other.to_owned(),
    }
}

fn empty_supply(name: &str, kind: PowerSupplyKind) -> PowerSupply {
    PowerSupply {
        name: name.to_owned(),
        kind,
        status: None,
        online: None,
        present: None,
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
        scope: None,
        temperature_celsius: None,
    }
}

#[cfg(test)]
mod tests {
    use super::{chemistry_name, tenths_kelvin_to_celsius};

    #[test]
    fn converts_battery_temperature() {
        let celsius = tenths_kelvin_to_celsius(2982).unwrap();
        assert!((celsius - 25.05).abs() < 0.01);
        assert_eq!(tenths_kelvin_to_celsius(0), None);
        assert_eq!(tenths_kelvin_to_celsius(u32::MAX), None);
    }

    #[test]
    fn maps_chemistry_codes() {
        assert_eq!(chemistry_name("Li-I"), "Lithium Ion");
        assert_eq!(chemistry_name("NiMH"), "Nickel-Metal Hydride");
        assert_eq!(chemistry_name("XYZ"), "XYZ");
    }
}
