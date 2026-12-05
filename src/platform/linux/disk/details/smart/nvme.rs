use std::path::Path;

use crate::sys::ffi::smart;

use super::SmartData;

fn u128_le(data: &[u8]) -> Option<u128> {
    Some(u128::from_le_bytes(data.try_into().ok()?))
}

fn controller_device(device: &str) -> Option<String> {
    let path = Path::new("/sys/class/block")
        .join(device)
        .join("device")
        .canonicalize()
        .ok()?;
    let name = path.file_name()?.to_str()?;
    Some(format!("/dev/{name}"))
}

fn parse(data: &[u8; 512]) -> SmartData {
    let critical_warning = data[0];
    let kelvin = u16::from_le_bytes([data[1], data[2]]);
    let percent_used = data[5] as f32;
    let power_on_hours = u128_le(&data[128..144]).map(|value| value.min(u64::MAX as u128) as u64);
    let media_errors = u128_le(&data[160..176]).map(|value| value.min(u64::MAX as u128) as u64);
    SmartData {
        healthy: Some(critical_warning & 0x1f == 0),
        temperature_celsius: (kelvin != 0).then_some(f32::from(kelvin) - 273.15),
        wear_level_percent: Some(percent_used),
        power_on_hours,
        reallocated_sectors: None,
        pending_sectors: None,
        media_errors,
    }
}

pub(super) fn read(device: &str) -> Option<SmartData> {
    let controller = controller_device(device);
    let namespace = format!("/dev/{device}");
    for path in controller.into_iter().chain(std::iter::once(namespace)) {
        if let Some(data) = smart::nvme_smart_log(Path::new(&path)) {
            return Some(parse(&data));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::parse;

    #[test]
    fn parses_smart_log_page() {
        let mut data = [0u8; 512];
        data[1..3].copy_from_slice(&300u16.to_le_bytes());
        data[5] = 12;
        data[128..144].copy_from_slice(&1234u128.to_le_bytes());
        data[160..176].copy_from_slice(&3u128.to_le_bytes());
        let health = parse(&data);
        assert_eq!(health.healthy, Some(true));
        assert!(
            health
                .temperature_celsius
                .is_some_and(|value| (value - 26.85).abs() < 0.01)
        );
        assert_eq!(health.wear_level_percent, Some(12.0));
        assert_eq!(health.power_on_hours, Some(1234));
        assert_eq!(health.media_errors, Some(3));

        data[0] = 0x04;
        assert_eq!(parse(&data).healthy, Some(false));
    }
}
