use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};

use crate::hardware::Battery;

pub(super) fn load() -> Vec<Battery> {
    let mut status = SYSTEM_POWER_STATUS::default();
    if unsafe { GetSystemPowerStatus(&mut status) }.is_err() {
        return Vec::new();
    }

    // 128 means "no system battery"; 255 means unknown.
    if status.BatteryFlag == 128 || status.BatteryFlag == 255 {
        return Vec::new();
    }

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

    vec![Battery {
        name: "Battery".to_owned(),
        status: Some(status_text.to_owned()),
        capacity: (status.BatteryLifePercent != 255)
            .then_some(f32::from(status.BatteryLifePercent)),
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
    }]
}
