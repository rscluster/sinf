use std::fs;
use std::path::Path;

use crate::hardware::{Bios, Board, Chassis, MemoryDevice};

use super::helpers::read_trim;

const DMI_ID: &str = "/sys/class/dmi/id";
const DMI_TABLE: &str = "/sys/firmware/dmi/tables/DMI";

pub(super) fn bios() -> Option<Bios> {
    let vendor = read_trim(&Path::new(DMI_ID).join("bios_vendor"));
    let version = read_trim(&Path::new(DMI_ID).join("bios_version"));
    let release_date = read_trim(&Path::new(DMI_ID).join("bios_date"));
    (vendor.is_some() || version.is_some() || release_date.is_some()).then_some(Bios {
        vendor,
        version,
        release_date,
    })
}

pub(super) fn board() -> Option<Board> {
    let vendor = read_trim(&Path::new(DMI_ID).join("board_vendor"));
    let name = read_trim(&Path::new(DMI_ID).join("board_name"));
    let version = read_trim(&Path::new(DMI_ID).join("board_version"));
    let serial = read_trim(&Path::new(DMI_ID).join("board_serial"));
    let asset_tag = read_trim(&Path::new(DMI_ID).join("board_asset_tag"));
    (vendor.is_some() || name.is_some()).then_some(Board {
        vendor,
        name,
        version,
        serial,
        asset_tag,
    })
}

pub(super) fn chassis() -> Option<Chassis> {
    let vendor = read_trim(&Path::new(DMI_ID).join("chassis_vendor"));
    let kind = read_trim(&Path::new(DMI_ID).join("chassis_type"))
        .and_then(|value| value.parse().ok())
        .and_then(chassis_kind);
    let serial = read_trim(&Path::new(DMI_ID).join("chassis_serial"));
    let asset_tag = read_trim(&Path::new(DMI_ID).join("chassis_asset_tag"));
    (vendor.is_some() || kind.is_some()).then_some(Chassis {
        vendor,
        kind,
        serial,
        asset_tag,
    })
}

#[cfg(all(feature = "fuzzing", target_os = "linux"))]
pub(super) fn fuzz_parse_memory(data: &[u8]) -> usize {
    parse_memory_devices(data).len()
}

pub(super) fn memory_devices() -> Vec<MemoryDevice> {
    let Ok(metadata) = fs::metadata(DMI_TABLE) else {
        return Vec::new();
    };
    if metadata.len() == 0 || metadata.len() > 1024 * 1024 {
        return Vec::new();
    }
    let Ok(data) = fs::read(DMI_TABLE) else {
        return Vec::new();
    };
    parse_memory_devices(&data)
}

fn chassis_kind(value: u32) -> Option<String> {
    let kind = match value {
        1 => "Other",
        2 => "Unknown",
        3 => "Desktop",
        4 => "Low Profile Desktop",
        5 => "Pizza Box",
        6 => "Mini Tower",
        7 => "Tower",
        8 => "Portable",
        9 => "Laptop",
        10 => "Notebook",
        11 => "Hand Held",
        12 => "Docking Station",
        13 => "All In One",
        14 => "Sub Notebook",
        15 => "Space-saving",
        16 => "Lunch Box",
        17 => "Main Server Chassis",
        18 => "Expansion Chassis",
        19 => "SubChassis",
        20 => "Bus Expansion Chassis",
        21 => "Peripheral Chassis",
        22 => "RAID Chassis",
        23 => "Rack Mount Chassis",
        24 => "Sealed-case PC",
        25 => "Multi-system",
        26 => "Compact PCI",
        27 => "Advanced TCA",
        28 => "Blade",
        29 => "Blade Enclosure",
        30 => "Tablet",
        31 => "Convertible",
        32 => "Detachable",
        33 => "IoT Gateway",
        34 => "Embedded PC",
        35 => "Mini PC",
        36 => "Stick PC",
        _ => return None,
    };
    Some(kind.to_string())
}

fn parse_memory_devices(data: &[u8]) -> Vec<MemoryDevice> {
    let mut out = Vec::new();
    let mut offset = 0;
    while offset + 4 <= data.len() {
        let kind = data[offset];
        let length = data[offset + 1] as usize;
        if length < 4 || offset + length > data.len() {
            break;
        }
        if kind == 127 {
            break;
        }
        let strings_end = match find_strings_end(data, offset + length) {
            Some(end) => end,
            None => break,
        };
        if kind == 17 {
            let formatted = &data[offset..offset + length];
            let strings = parse_strings(&data[offset + length..strings_end]);
            if let Some(device) = parse_memory_device(formatted, &strings) {
                out.push(device);
            }
        }
        offset = strings_end + 2;
    }
    out
}

fn find_strings_end(data: &[u8], start: usize) -> Option<usize> {
    let mut i = start;
    while i + 1 < data.len() {
        if data[i] == 0 && data[i + 1] == 0 {
            return Some(i);
        }
        i += 1;
    }
    None
}

fn parse_strings(data: &[u8]) -> Vec<String> {
    let mut strings = Vec::new();
    for part in data.split(|b| *b == 0) {
        if part.is_empty() {
            continue;
        }
        strings.push(String::from_utf8_lossy(part).trim().to_string());
    }
    strings
}

fn string_at(strings: &[String], index: usize) -> Option<String> {
    if index == 0 {
        return None;
    }
    strings
        .get(index - 1)
        .filter(|value| !value.is_empty())
        .cloned()
}

fn parse_memory_device(formatted: &[u8], strings: &[String]) -> Option<MemoryDevice> {
    if formatted.len() < 0x15 {
        return None;
    }
    let raw_size = u16::from_le_bytes([formatted[0x0c], formatted[0x0d]]);
    let is_populated = raw_size != 0;
    let size_bytes = match raw_size {
        0 | 0xffff => None,
        0x7fff if formatted.len() >= 0x20 => {
            let mb = u32::from_le_bytes([
                formatted[0x1c],
                formatted[0x1d],
                formatted[0x1e],
                formatted[0x1f],
            ]);
            Some(mb as u64 * 1024 * 1024)
        }
        value if value & 0x8000 != 0 => Some((value & 0x7fff) as u64 * 1024),
        value => Some(value as u64 * 1024 * 1024),
    };
    let speed_mts = formatted
        .get(0x15..0x17)
        .map(|v| u16::from_le_bytes([v[0], v[1]]) as u32)
        .filter(|value| *value != 0);
    let configured_speed_mts = formatted
        .get(0x20..0x22)
        .map(|v| u16::from_le_bytes([v[0], v[1]]) as u32)
        .filter(|value| *value != 0);
    let memory_type = formatted.get(0x12).and_then(|value| memory_type(*value));
    let form_factor = formatted.get(0x0e).and_then(|value| form_factor(*value));
    Some(MemoryDevice {
        locator: formatted
            .get(0x10)
            .and_then(|index| string_at(strings, *index as usize)),
        bank: formatted
            .get(0x11)
            .and_then(|index| string_at(strings, *index as usize)),
        is_populated,
        size_bytes,
        speed_mts,
        configured_speed_mts,
        memory_type,
        form_factor,
        manufacturer: formatted
            .get(0x17)
            .and_then(|index| string_at(strings, *index as usize)),
        serial: formatted
            .get(0x18)
            .and_then(|index| string_at(strings, *index as usize)),
        part_number: formatted
            .get(0x1a)
            .and_then(|index| string_at(strings, *index as usize)),
    })
}

fn memory_type(value: u8) -> Option<String> {
    let name = match value {
        0x01 => "Other",
        0x02 => "Unknown",
        0x03 => "DRAM",
        0x04 => "EDRAM",
        0x05 => "VRAM",
        0x06 => "SRAM",
        0x07 => "RAM",
        0x08 => "ROM",
        0x09 => "Flash",
        0x0a => "EEPROM",
        0x0b => "FEPROM",
        0x0c => "EPROM",
        0x0d => "CDRAM",
        0x0e => "3DRAM",
        0x0f => "SDRAM",
        0x10 => "SGRAM",
        0x11 => "RDRAM",
        0x12 => "DDR",
        0x13 => "DDR2",
        0x14 => "DDR2 FB-DIMM",
        0x18 => "DDR3",
        0x1a => "DDR4",
        0x1b => "LPDDR",
        0x1c => "LPDDR2",
        0x1d => "LPDDR3",
        0x1e => "LPDDR4",
        0x1f => "Logical non-volatile",
        0x20 => "HBM",
        0x21 => "HBM2",
        0x22 => "DDR5",
        0x23 => "LPDDR5",
        _ => return None,
    };
    Some(name.to_string())
}

fn form_factor(value: u8) -> Option<String> {
    let name = match value {
        0x01 => "Other",
        0x02 => "Unknown",
        0x03 => "SIMM",
        0x04 => "SIP",
        0x05 => "Chip",
        0x06 => "DIP",
        0x07 => "ZIP",
        0x08 => "Proprietary Card",
        0x09 => "DIMM",
        0x0a => "TSOP",
        0x0b => "Row of chips",
        0x0c => "RIMM",
        0x0d => "SODIMM",
        0x0e => "SRIMM",
        0x0f => "FB-DIMM",
        0x10 => "Die",
        _ => return None,
    };
    Some(name.to_string())
}

#[cfg(test)]
mod tests {
    use super::parse_memory_devices;

    #[test]
    fn parse_memory_devices_does_not_panic_on_truncated_data() {
        for len in 0..40 {
            let _ = parse_memory_devices(&vec![17; len]);
        }
    }

    #[test]
    fn parse_memory_devices_does_not_panic_on_random_data() {
        let mut state = 0x1234_5678_u32;
        for len in 0..256 {
            let mut data = vec![0_u8; len];
            for byte in &mut data {
                state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                *byte = (state >> 24) as u8;
            }
            let _ = parse_memory_devices(&data);
        }
    }

    #[test]
    fn parses_memory_device() {
        let mut data = vec![0u8; 0x28];
        data[0] = 17;
        data[1] = 0x28;
        data[0x0c] = 16;
        data[0x0e] = 0x09;
        data[0x10] = 1;
        data[0x11] = 2;
        data[0x12] = 0x1a;
        data[0x15] = 0x00;
        data[0x16] = 0x0d;
        data[0x17] = 3;
        data[0x18] = 4;
        data[0x1a] = 5;
        let strings = b"DIMM0\0BANK0\0Samsung\0SN123\0PN42\0\0";
        data.extend_from_slice(strings);
        let devices = parse_memory_devices(&data);
        assert_eq!(devices.len(), 1);
        let device = &devices[0];
        assert_eq!(device.locator.as_deref(), Some("DIMM0"));
        assert_eq!(device.bank.as_deref(), Some("BANK0"));
        assert!(device.is_populated);
        assert_eq!(device.size_bytes, Some(16 * 1024 * 1024));
        assert_eq!(device.memory_type.as_deref(), Some("DDR4"));
        assert_eq!(device.manufacturer.as_deref(), Some("Samsung"));
        assert_eq!(device.serial.as_deref(), Some("SN123"));
        assert_eq!(device.part_number.as_deref(), Some("PN42"));
    }

    #[test]
    fn parses_empty_memory_slot() {
        let mut data = vec![0u8; 0x28];
        data[0] = 17;
        data[1] = 0x28;
        data[0x0c] = 0;
        data[0x0d] = 0;
        data[0x10] = 1;
        data[0x11] = 2;
        let strings = b"DIMM1\0BANK1\0\0";
        data.extend_from_slice(strings);
        let devices = parse_memory_devices(&data);
        assert_eq!(devices.len(), 1);
        let device = &devices[0];
        assert!(!device.is_populated);
        assert_eq!(device.size_bytes, None);
        assert_eq!(device.locator.as_deref(), Some("DIMM1"));
        assert_eq!(device.bank.as_deref(), Some("BANK1"));
        assert_eq!(device.speed_mts, None);
    }
}
