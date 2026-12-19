use std::fs;
use std::path::Path;

use crate::hardware::{Battery, PowerSupply, PowerSupplyKind};

use super::helpers::{read_bool, read_trim, read_u32, read_u64};

pub(super) fn load() -> (Vec<Battery>, Vec<PowerSupply>) {
    load_from(Path::new("/sys/class/power_supply"))
}

pub(super) fn load_from(root: &Path) -> (Vec<Battery>, Vec<PowerSupply>) {
    let Ok(entries) = fs::read_dir(root) else {
        return (Vec::new(), Vec::new());
    };
    let mut power_supplies: Vec<PowerSupply> = entries
        .flatten()
        .filter_map(|entry| {
            let path = entry.path();
            let name = path.file_name()?.to_string_lossy().into_owned();
            let kind = PowerSupplyKind::parse(read_trim(&path.join("type")).as_deref());
            Some(PowerSupply {
                name,
                kind,
                status: read_trim(&path.join("status")),
                online: read_u64(&path.join("online")).map(|value| value != 0),
                present: read_bool(&path.join("present")),
                capacity: read_f32(&path.join("capacity")),
                capacity_level: read_trim(&path.join("capacity_level")),
                energy_now: read_u64(&path.join("energy_now")),
                energy_full: read_u64(&path.join("energy_full")),
                energy_design: read_u64(&path.join("energy_full_design")),
                charge_now: read_u64(&path.join("charge_now")),
                charge_full: read_u64(&path.join("charge_full")),
                charge_design: read_u64(&path.join("charge_full_design")),
                power_draw: read_u64(&path.join("power_now")),
                voltage: read_u64(&path.join("voltage_now")),
                current: read_u64(&path.join("current_now")),
                time_to_empty_seconds: read_u64(&path.join("time_to_empty_now")),
                time_to_full_seconds: read_u64(&path.join("time_to_full_now")),
                cycle_count: read_u32(&path.join("cycle_count")),
                health: read_trim(&path.join("health")),
                manufacturer: read_trim(&path.join("manufacturer")),
                model: read_trim(&path.join("model_name")),
                serial: read_trim(&path.join("serial_number")),
                technology: read_trim(&path.join("technology")),
                scope: read_trim(&path.join("scope")),
                temperature_celsius: read_temperature(&path.join("temp")),
            })
        })
        .collect();
    power_supplies.sort_by(|a, b| a.name.cmp(&b.name));
    let batteries = power_supplies
        .iter()
        .filter(|supply| supply.kind == PowerSupplyKind::Battery)
        .map(battery_from_supply)
        .collect();
    (batteries, power_supplies)
}

fn battery_from_supply(supply: &PowerSupply) -> Battery {
    Battery {
        name: supply.name.clone(),
        status: supply.status.clone(),
        capacity: supply.capacity,
        energy_now: supply.energy_now,
        energy_full: supply.energy_full,
        power_draw: supply.power_draw,
        voltage: supply.voltage,
        cycle_count: supply.cycle_count,
        health: supply.health.clone(),
        manufacturer: supply.manufacturer.clone(),
        model: supply.model.clone(),
        serial: supply.serial.clone(),
        technology: supply.technology.clone(),
    }
}

fn read_f32(path: &Path) -> Option<f32> {
    read_trim(path)?.parse().ok()
}

fn read_temperature(path: &Path) -> Option<f32> {
    let tenths: i64 = read_trim(path)?.parse().ok()?;
    Some(tenths as f32 / 10.0)
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    use crate::hardware::PowerSupplyKind;

    fn write(dir: &Path, name: &str, value: &str) {
        fs::write(dir.join(name), value).unwrap();
    }

    #[test]
    fn loads_battery_ups_mains_and_usb_supplies() {
        let root = tempfile::tempdir().unwrap();

        let battery = root.path().join("BAT0");
        fs::create_dir(&battery).unwrap();
        for (name, value) in [
            ("type", "Battery"),
            ("status", "Discharging"),
            ("present", "1"),
            ("online", "0"),
            ("capacity", "75"),
            ("capacity_level", "Normal"),
            ("energy_now", "50000000"),
            ("energy_full", "60000000"),
            ("energy_full_design", "65000000"),
            ("charge_now", "4000000"),
            ("charge_full", "4500000"),
            ("charge_full_design", "5000000"),
            ("power_now", "12000000"),
            ("voltage_now", "11800000"),
            ("current_now", "1000000"),
            ("time_to_empty_now", "3600"),
            ("time_to_full_now", "1800"),
            ("cycle_count", "250"),
            ("health", "Good"),
            ("manufacturer", "ACME"),
            ("model_name", "X1"),
            ("serial_number", "SN1"),
            ("technology", "Li-ion"),
            ("scope", "System"),
            ("temp", "305"),
        ] {
            write(&battery, name, value);
        }

        let ups = root.path().join("UPS0");
        fs::create_dir(&ups).unwrap();
        write(&ups, "type", "UPS");
        write(&ups, "online", "1");
        write(&ups, "present", "1");
        write(&ups, "capacity_level", "Low");

        let mains = root.path().join("AC0");
        fs::create_dir(&mains).unwrap();
        write(&mains, "type", "Mains");
        write(&mains, "online", "2");

        let usb = root.path().join("USB0");
        fs::create_dir(&usb).unwrap();
        write(&usb, "type", "USB_DCP");
        write(&usb, "online", "1");

        let (batteries, supplies) = super::load_from(root.path());

        assert_eq!(batteries.len(), 1);
        let legacy = &batteries[0];
        assert_eq!(legacy.name, "BAT0");
        assert_eq!(legacy.status.as_deref(), Some("Discharging"));
        assert_eq!(legacy.capacity, Some(75.0));
        assert_eq!(legacy.energy_now, Some(50_000_000));
        assert_eq!(legacy.energy_full, Some(60_000_000));
        assert_eq!(legacy.power_draw, Some(12_000_000));
        assert_eq!(legacy.voltage, Some(11_800_000));
        assert_eq!(legacy.cycle_count, Some(250));
        assert_eq!(legacy.model.as_deref(), Some("X1"));

        assert_eq!(supplies.len(), 4);
        let battery = supplies
            .iter()
            .find(|supply| supply.name == "BAT0")
            .unwrap();
        assert_eq!(battery.kind, PowerSupplyKind::Battery);
        assert_eq!(battery.online, Some(false));
        assert_eq!(battery.present, Some(true));
        assert_eq!(battery.capacity_level.as_deref(), Some("Normal"));
        assert_eq!(battery.energy_design, Some(65_000_000));
        assert_eq!(battery.charge_now, Some(4_000_000));
        assert_eq!(battery.charge_full, Some(4_500_000));
        assert_eq!(battery.charge_design, Some(5_000_000));
        assert_eq!(battery.current, Some(1_000_000));
        assert_eq!(battery.time_to_empty_seconds, Some(3600));
        assert_eq!(battery.time_to_full_seconds, Some(1800));
        assert_eq!(battery.health.as_deref(), Some("Good"));
        assert_eq!(battery.manufacturer.as_deref(), Some("ACME"));
        assert_eq!(battery.serial.as_deref(), Some("SN1"));
        assert_eq!(battery.technology.as_deref(), Some("Li-ion"));
        assert_eq!(battery.scope.as_deref(), Some("System"));
        assert_eq!(battery.temperature_celsius, Some(30.5));

        let ups = supplies
            .iter()
            .find(|supply| supply.name == "UPS0")
            .unwrap();
        assert_eq!(ups.kind, PowerSupplyKind::Ups);
        assert_eq!(ups.online, Some(true));
        assert_eq!(ups.present, Some(true));
        assert_eq!(ups.capacity_level.as_deref(), Some("Low"));

        let mains = supplies.iter().find(|supply| supply.name == "AC0").unwrap();
        assert_eq!(mains.kind, PowerSupplyKind::Mains);
        assert_eq!(mains.online, Some(true));

        let usb = supplies
            .iter()
            .find(|supply| supply.name == "USB0")
            .unwrap();
        assert_eq!(usb.kind, PowerSupplyKind::Usb);
        assert_eq!(usb.online, Some(true));
    }

    #[test]
    fn missing_type_is_unknown_and_invalid_values_are_none() {
        let root = tempfile::tempdir().unwrap();
        let entry = root.path().join("UNKNOWN0");
        fs::create_dir(&entry).unwrap();
        write(&entry, "capacity", "not-a-number");
        write(&entry, "temp", "hot");
        write(&entry, "present", "2");

        let (batteries, supplies) = super::load_from(root.path());
        assert!(batteries.is_empty());
        assert_eq!(supplies.len(), 1);
        let supply = &supplies[0];
        assert_eq!(supply.kind, PowerSupplyKind::Unknown);
        assert_eq!(supply.capacity, None);
        assert_eq!(supply.temperature_celsius, None);
        assert_eq!(supply.present, None);
    }

    #[test]
    fn other_type_is_preserved() {
        let root = tempfile::tempdir().unwrap();
        let entry = root.path().join("WIP0");
        fs::create_dir(&entry).unwrap();
        write(&entry, "type", "Wipower");

        let (batteries, supplies) = super::load_from(root.path());
        assert!(batteries.is_empty());
        assert_eq!(supplies.len(), 1);
        assert_eq!(
            supplies[0].kind,
            PowerSupplyKind::Other("Wipower".to_string())
        );
    }

    #[test]
    fn missing_root_returns_empty() {
        let root = tempfile::tempdir().unwrap();
        let (batteries, supplies) = super::load_from(&root.path().join("missing"));
        assert!(batteries.is_empty());
        assert!(supplies.is_empty());
    }
}
