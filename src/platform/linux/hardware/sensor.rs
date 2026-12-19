use std::fs;
use std::path::Path;

use crate::hardware::{Sensor, SensorKind};

use super::helpers::{read_bool, read_trim, read_u64};

pub(super) fn load() -> Vec<Sensor> {
    load_from(Path::new("/sys/class/hwmon"))
}

fn load_from(root: &Path) -> Vec<Sensor> {
    let Ok(entries) = fs::read_dir(root) else {
        return Vec::new();
    };
    let mut sensors = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        let device = read_trim(&path.join("name")).unwrap_or_else(|| "hwmon".to_string());
        let Some(hwmon) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        collect(&path, hwmon, &device, &mut sensors);
    }
    sensors.sort_by(|a, b| a.id.cmp(&b.id));
    sensors
}

fn collect(path: &Path, hwmon: &str, device: &str, out: &mut Vec<Sensor>) {
    let Ok(entries) = fs::read_dir(path) else {
        return;
    };
    for entry in entries.flatten() {
        let file_name = entry.file_name().to_string_lossy().into_owned();
        let Some((prefix, channel)) = parse_name(&file_name) else {
            continue;
        };
        let channel_path = path.join(&file_name);
        let Some(raw) = read_u64(&channel_path) else {
            continue;
        };
        let label = read_trim(&path.join(format!("{prefix}{channel}_label")))
            .unwrap_or_else(|| format!("{prefix}{channel}"));
        let kind = match prefix {
            "temp" => SensorKind::Temperature,
            "fan" => SensorKind::Fan,
            "in" => SensorKind::Voltage,
            "curr" => SensorKind::Current,
            "power" => SensorKind::Power,
            "humidity" => SensorKind::Humidity,
            "pwm" => SensorKind::Pwm,
            "energy" => SensorKind::Energy,
            _ => SensorKind::Other,
        };
        let min = read_u64(&path.join(format!("{prefix}{channel}_min")))
            .map(|value| scale(prefix, value));
        let max = read_u64(&path.join(format!("{prefix}{channel}_max")))
            .map(|value| scale(prefix, value));
        let critical = match prefix {
            "temp" | "in" | "curr" | "power" => {
                read_u64(&path.join(format!("{prefix}{channel}_crit")))
                    .map(|value| scale(prefix, value))
            }
            _ => None,
        };
        let alarm = read_bool(&path.join(format!("{prefix}{channel}_alarm")));
        out.push(Sensor {
            id: format!("{hwmon}_{file_name}"),
            device: device.to_string(),
            label,
            kind,
            value: scale(prefix, raw),
            min,
            max,
            critical,
            alarm,
        });
    }
}

fn parse_name(name: &str) -> Option<(&str, &str)> {
    if let Some(stem) = name.strip_suffix("_input") {
        let split = stem.find(|c: char| c.is_ascii_digit())?;
        let (prefix, channel) = stem.split_at(split);
        return matches!(
            prefix,
            "temp" | "fan" | "in" | "curr" | "power" | "energy" | "humidity"
        )
        .then_some((prefix, channel));
    }
    let channel = name.strip_prefix("pwm")?;
    (!channel.is_empty() && channel.bytes().all(|byte| byte.is_ascii_digit()))
        .then_some(("pwm", channel))
}

/// Converts a raw hwmon value into the unit of the sensor.
///
/// hwmon reports temperature, voltage, current and humidity in milli-units,
/// power and energy in micro-units, fan speed in RPM and PWM raw in 0-255.
fn scale(prefix: &str, value: u64) -> f32 {
    match prefix {
        "temp" | "in" | "curr" | "humidity" => value as f32 / 1000.0,
        "power" | "energy" => value as f32 / 1_000_000.0,
        _ => value as f32,
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use crate::hardware::SensorKind;

    #[test]
    fn parses_temperature_with_limits_and_alarm() {
        let root = tempfile::tempdir().unwrap();
        let hwmon = root.path().join("hwmon0");
        fs::create_dir(&hwmon).unwrap();
        for (name, value) in [
            ("name", "k10temp"),
            ("temp1_input", "42500"),
            ("temp1_min", "0"),
            ("temp1_max", "80000"),
            ("temp1_crit", "100000"),
            ("temp1_alarm", "1"),
            ("temp1_label", "Tctl"),
        ] {
            fs::write(hwmon.join(name), value).unwrap();
        }

        let sensors = super::load_from(root.path());
        assert_eq!(sensors.len(), 1);
        let sensor = &sensors[0];
        assert_eq!(sensor.id, "hwmon0_temp1_input");
        assert_eq!(sensor.device, "k10temp");
        assert_eq!(sensor.label, "Tctl");
        assert_eq!(sensor.kind, SensorKind::Temperature);
        assert_eq!(sensor.value, 42.5);
        assert_eq!(sensor.min, Some(0.0));
        assert_eq!(sensor.max, Some(80.0));
        assert_eq!(sensor.critical, Some(100.0));
        assert_eq!(sensor.alarm, Some(true));
    }

    #[test]
    fn parses_humidity_pwm_fan_and_energy() {
        let root = tempfile::tempdir().unwrap();
        let hwmon = root.path().join("hwmon1");
        fs::create_dir(&hwmon).unwrap();
        for (name, value) in [
            ("name", "nct6775"),
            ("humidity1_input", "45500"),
            ("humidity1_min", "10000"),
            ("humidity1_max", "90000"),
            ("humidity1_alarm", "0"),
            ("pwm1", "128"),
            ("pwm1_enable", "2"),
            ("fan1_input", "1200"),
            ("energy1_input", "1234567"),
        ] {
            fs::write(hwmon.join(name), value).unwrap();
        }

        let sensors = super::load_from(root.path());
        assert_eq!(sensors.len(), 4);

        let humidity = sensors
            .iter()
            .find(|sensor| sensor.id == "hwmon1_humidity1_input")
            .unwrap();
        assert_eq!(humidity.kind, SensorKind::Humidity);
        assert_eq!(humidity.value, 45.5);
        assert_eq!(humidity.min, Some(10.0));
        assert_eq!(humidity.max, Some(90.0));
        assert_eq!(humidity.alarm, Some(false));

        let pwm = sensors
            .iter()
            .find(|sensor| sensor.id == "hwmon1_pwm1")
            .unwrap();
        assert_eq!(pwm.kind, SensorKind::Pwm);
        assert_eq!(pwm.label, "pwm1");
        assert_eq!(pwm.value, 128.0);
        assert_eq!(pwm.min, None);
        assert_eq!(pwm.max, None);
        assert_eq!(pwm.critical, None);
        assert_eq!(pwm.alarm, None);

        let fan = sensors
            .iter()
            .find(|sensor| sensor.id == "hwmon1_fan1_input")
            .unwrap();
        assert_eq!(fan.kind, SensorKind::Fan);
        assert_eq!(fan.value, 1200.0);

        let energy = sensors
            .iter()
            .find(|sensor| sensor.id == "hwmon1_energy1_input")
            .unwrap();
        assert_eq!(energy.kind, SensorKind::Energy);
        assert!((energy.value - 1.234_567).abs() < 1e-5);
    }

    #[test]
    fn parses_voltage_current_and_power_critical_limits() {
        let root = tempfile::tempdir().unwrap();
        let hwmon = root.path().join("hwmon2");
        fs::create_dir(&hwmon).unwrap();
        for (name, value) in [
            ("name", "test"),
            ("in1_input", "12000"),
            ("in1_min", "0"),
            ("in1_max", "15000"),
            ("in1_crit", "16000"),
            ("curr1_input", "1500"),
            ("curr1_crit", "2000"),
            ("power1_input", "5000000"),
            ("power1_crit", "10000000"),
        ] {
            fs::write(hwmon.join(name), value).unwrap();
        }

        let sensors = super::load_from(root.path());
        let voltage = sensors
            .iter()
            .find(|sensor| sensor.id == "hwmon2_in1_input")
            .unwrap();
        assert_eq!(voltage.kind, SensorKind::Voltage);
        assert_eq!(voltage.value, 12.0);
        assert_eq!(voltage.min, Some(0.0));
        assert_eq!(voltage.max, Some(15.0));
        assert_eq!(voltage.critical, Some(16.0));

        let current = sensors
            .iter()
            .find(|sensor| sensor.id == "hwmon2_curr1_input")
            .unwrap();
        assert_eq!(current.kind, SensorKind::Current);
        assert_eq!(current.value, 1.5);
        assert_eq!(current.critical, Some(2.0));

        let power = sensors
            .iter()
            .find(|sensor| sensor.id == "hwmon2_power1_input")
            .unwrap();
        assert_eq!(power.kind, SensorKind::Power);
        assert_eq!(power.value, 5.0);
        assert_eq!(power.critical, Some(10.0));
    }

    #[test]
    fn ignores_non_channel_files() {
        let root = tempfile::tempdir().unwrap();
        let hwmon = root.path().join("hwmon3");
        fs::create_dir(&hwmon).unwrap();
        for (name, value) in [
            ("name", "test"),
            ("pwm1_enable", "1"),
            ("pwm2_mode", "0"),
            ("temp1_type", "1"),
            ("update_interval", "1000"),
        ] {
            fs::write(hwmon.join(name), value).unwrap();
        }
        assert!(super::load_from(root.path()).is_empty());
    }
}
