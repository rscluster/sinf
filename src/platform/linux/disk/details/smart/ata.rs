use std::path::Path;

use crate::sys::ffi::smart;

use super::SmartData;

fn raw48(entry: &[u8]) -> u64 {
    let mut bytes = [0u8; 8];
    bytes[..6].copy_from_slice(&entry[5..11]);
    u64::from_le_bytes(bytes)
}

fn attribute(data: &[u8], id: u8) -> Option<&[u8]> {
    (0..30).find_map(|index| {
        let offset = 2 + index * 12;
        (data.get(offset).copied() == Some(id))
            .then(|| data.get(offset..offset + 12))
            .flatten()
    })
}

fn parse(data: &[u8], is_ssd: bool) -> SmartData {
    let temperature = attribute(data, 194)
        .or_else(|| attribute(data, 190))
        .map(|entry| entry[5])
        .filter(|value| (1..=127).contains(value))
        .map(f32::from);
    let power_on_hours = attribute(data, 9).map(|entry| raw48(entry) & 0x00ff_ffff);
    let reallocated_sectors = attribute(data, 5).map(|entry| raw48(entry) & 0xffff);
    let pending_sectors = attribute(data, 197).map(raw48);
    let media_errors = attribute(data, 198)
        .or_else(|| attribute(data, 187))
        .map(raw48);
    let wear_level_percent = is_ssd
        .then(|| attribute(data, 231).map(|entry| entry[3]))
        .flatten()
        .filter(|value| *value <= 100)
        .map(|value| f32::from(100 - value));
    SmartData {
        healthy: Some(pending_sectors.unwrap_or(0) == 0 && media_errors.unwrap_or(0) == 0),
        temperature_celsius: temperature,
        wear_level_percent,
        power_on_hours,
        reallocated_sectors,
        pending_sectors,
        media_errors,
    }
}

pub(super) fn read(device: &str, is_ssd: bool) -> Option<SmartData> {
    let device = format!("/dev/{device}");
    let data = smart::ata_smart_data(Path::new(&device))?;
    Some(parse(&data, is_ssd))
}

#[cfg(test)]
mod tests {
    use super::parse;

    fn set_attribute(data: &mut [u8], index: usize, id: u8, current: u8, raw: [u8; 6]) {
        let offset = 2 + index * 12;
        data[offset] = id;
        data[offset + 3] = current;
        data[offset + 5..offset + 11].copy_from_slice(&raw);
    }

    #[test]
    fn parses_smart_attributes() {
        let mut data = [0u8; 512];
        set_attribute(&mut data, 0, 194, 100, [35, 0, 0, 0, 0, 0]);
        set_attribute(&mut data, 1, 9, 100, [210, 4, 0, 0, 0, 0]);
        set_attribute(&mut data, 2, 5, 100, [2, 0, 0, 0, 0, 0]);
        set_attribute(&mut data, 3, 197, 100, [0, 0, 0, 0, 0, 0]);
        set_attribute(&mut data, 4, 198, 100, [0, 0, 0, 0, 0, 0]);
        set_attribute(&mut data, 5, 231, 90, [0, 0, 0, 0, 0, 0]);

        let health = parse(&data, true);
        assert_eq!(health.healthy, Some(true));
        assert_eq!(health.temperature_celsius, Some(35.0));
        assert_eq!(health.power_on_hours, Some(1234));
        assert_eq!(health.reallocated_sectors, Some(2));
        assert_eq!(health.wear_level_percent, Some(10.0));
    }
}
