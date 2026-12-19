use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};

use crate::hardware::{Battery, PowerSupply, PowerSupplyKind};

pub(super) fn load() -> (Vec<Battery>, Vec<PowerSupply>) {
    let mut status = SYSTEM_POWER_STATUS::default();
    if unsafe { GetSystemPowerStatus(&mut status) }.is_err() {
        return (Vec::new(), Vec::new());
    }

    let mut batteries = Vec::new();
    let mut power_supplies = Vec::new();

    let ac_online = match status.ACLineStatus {
        0 => Some(false),
        1 => Some(true),
        _ => None,
    };
    if let Some(online) = ac_online {
        let mut supply = empty_supply("AC", PowerSupplyKind::Mains);
        supply.online = Some(online);
        power_supplies.push(supply);
    }

    // 128 means "no system battery"; 255 means unknown.
    if status.BatteryFlag != 128 && status.BatteryFlag != 255 {
        let status_text = if status.ACLineStatus == 1 {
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
        };
        let capacity =
            (status.BatteryLifePercent != 255).then_some(f32::from(status.BatteryLifePercent));

        batteries.push(Battery {
            name: "Battery".to_owned(),
            status: Some(status_text.to_owned()),
            capacity,
            energy_now: None,
            energy_full: None,
            power_draw: None,
            voltage: None,
            cycle_count: None,
            health: None,
            manufacturer: None,
            model: None,
            serial: None,
            technology: None,
        });

        let mut supply = empty_supply("Battery", PowerSupplyKind::Battery);
        supply.status = Some(status_text.to_owned());
        supply.present = Some(true);
        supply.capacity = capacity;
        supply.time_to_empty_seconds =
            (status.BatteryLifeTime != u32::MAX).then_some(u64::from(status.BatteryLifeTime));
        power_supplies.push(supply);
    }

    (batteries, power_supplies)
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
