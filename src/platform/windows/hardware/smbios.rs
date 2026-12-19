use crate::hardware::{Bios, Board, Chassis, MemoryDevice};

use crate::sys::ffi::{SMBIOSBiosInformation, SMBIOSSystemEnclosure};
use crate::sys::smbios::{parse_smbios, parse_smbios_all, parse_smbios_raw, string_value};

pub(super) fn load(
    table: Option<&[u8]>,
) -> (
    Option<Bios>,
    Option<Board>,
    Option<Chassis>,
    Vec<MemoryDevice>,
) {
    let Some(table) = table else {
        return (None, None, None, Vec::new());
    };

    let bios = parse_smbios::<SMBIOSBiosInformation>(table, 0).and_then(|(info, strings)| {
        let vendor = string_value(&strings, info.vendor);
        let version = string_value(&strings, info.version);
        let release_date = string_value(&strings, info.release_date);
        (vendor.is_some() || version.is_some() || release_date.is_some()).then_some(Bios {
            vendor,
            version,
            release_date,
        })
    });

    let board = parse_smbios_raw(table, 2).map(|(data, strings)| Board {
        vendor: data.get(4).and_then(|index| string_value(&strings, *index)),
        name: data.get(5).and_then(|index| string_value(&strings, *index)),
        version: data.get(6).and_then(|index| string_value(&strings, *index)),
        serial: data.get(7).and_then(|index| string_value(&strings, *index)),
        asset_tag: data.get(8).and_then(|index| string_value(&strings, *index)),
    });

    let chassis = parse_smbios::<SMBIOSSystemEnclosure>(table, 3).map(|(info, strings)| Chassis {
        vendor: string_value(&strings, info.manufacturer),
        kind: chassis_kind(info.enclosure_type),
        serial: string_value(&strings, info.serial_number),
        asset_tag: string_value(&strings, info.asset_tag),
    });

    let memory_devices = parse_smbios_all(table, 17)
        .into_iter()
        .filter_map(|(data, strings)| parse_memory_device(data, &strings))
        .collect();

    (bios, board, chassis, memory_devices)
}

fn parse_memory_device(data: &[u8], strings: &[&str]) -> Option<MemoryDevice> {
    if data.len() < 0x1B {
        return None;
    }

    let raw_size = u16::from_le_bytes([data[0x0C], data[0x0D]]);
    let is_populated = raw_size != 0;

    let extended_size = (data.len() >= 0x20)
        .then(|| u32::from_le_bytes([data[0x1C], data[0x1D], data[0x1E], data[0x1F]]));
    let size_bytes = match raw_size {
        0 | 0xFFFF => None,
        0x7FFF => extended_size
            .filter(|size| *size != 0 && *size != u32::MAX)
            .map(|size| u64::from(size) * 1024 * 1024),
        value if value & 0x8000 != 0 => Some(u64::from(value & 0x7FFF) * 1024),
        value => Some(u64::from(value) * 1024 * 1024),
    };

    let speed = u16::from_le_bytes([data[0x15], data[0x16]]);
    let configured_speed = (data.len() >= 0x22)
        .then(|| u16::from_le_bytes([data[0x20], data[0x21]]))
        .filter(|value| *value != 0);

    Some(MemoryDevice {
        locator: string_value(strings, *data.get(0x10)?),
        bank: string_value(strings, *data.get(0x11)?),
        is_populated,
        size_bytes,
        speed_mts: (speed != 0).then_some(u32::from(speed)),
        configured_speed_mts: configured_speed.map(u32::from),
        memory_type: memory_type(*data.get(0x12)?),
        form_factor: form_factor(*data.get(0x0E)?),
        manufacturer: string_value(strings, *data.get(0x17)?),
        serial: string_value(strings, *data.get(0x18)?),
        part_number: string_value(strings, *data.get(0x1A)?),
    })
}

fn chassis_kind(value: u8) -> Option<String> {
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
    Some(kind.to_owned())
}

fn form_factor(value: u8) -> Option<String> {
    let kind = match value {
        1 => "Other",
        2 => "Unknown",
        3 => "SIMM",
        4 => "SIP",
        5 => "Chip",
        6 => "DIP",
        7 => "ZIP",
        8 => "Proprietary Card",
        9 => "DIMM",
        10 => "TSOP",
        11 => "Row of chips",
        12 => "RIMM",
        13 => "SODIMM",
        14 => "SRIMM",
        15 => "FB-DIMM",
        16 => "Die",
        _ => return None,
    };
    Some(kind.to_owned())
}

fn memory_type(value: u8) -> Option<String> {
    let kind = match value {
        1 => "Other",
        2 => "Unknown",
        3 => "DRAM",
        4 => "EDRAM",
        5 => "VRAM",
        6 => "SRAM",
        7 => "RAM",
        8 => "ROM",
        9 => "Flash",
        10 => "EEPROM",
        11 => "FEPROM",
        12 => "EPROM",
        13 => "CDRAM",
        14 => "3DRAM",
        15 => "SDRAM",
        16 => "SGRAM",
        17 => "RDRAM",
        18 => "DDR",
        19 => "DDR2",
        20 => "DDR2 FB-DIMM",
        24 => "DDR3",
        25 => "FBD2",
        26 => "DDR4",
        27 => "LPDDR",
        28 => "LPDDR2",
        29 => "LPDDR3",
        30 => "LPDDR4",
        34 => "DDR5",
        35 => "LPDDR5",
        _ => return None,
    };
    Some(kind.to_owned())
}

#[cfg(test)]
mod tests {
    use super::{form_factor, memory_type, parse_memory_device};

    #[test]
    fn parses_memory_device_size_and_strings() {
        let mut data = vec![0u8; 0x28];
        data[0x0C..0x0E].copy_from_slice(&4096u16.to_le_bytes());
        data[0x0E] = 9; // DIMM
        data[0x10] = 1;
        data[0x11] = 2;
        data[0x12] = 26; // DDR4
        data[0x15..0x17].copy_from_slice(&3200u16.to_le_bytes());
        data[0x17] = 3;
        data[0x18] = 4;
        data[0x1A] = 5;
        data[0x20..0x22].copy_from_slice(&2933u16.to_le_bytes());

        let strings = ["DIMM_A1", "BANK 0", "ACME", "SN123", "PART-42"];
        let device = parse_memory_device(&data, &strings).unwrap();
        assert!(device.is_populated);
        assert_eq!(device.size_bytes, Some(4096 * 1024 * 1024));
        assert_eq!(device.locator.as_deref(), Some("DIMM_A1"));
        assert_eq!(device.bank.as_deref(), Some("BANK 0"));
        assert_eq!(device.speed_mts, Some(3200));
        assert_eq!(device.configured_speed_mts, Some(2933));
        assert_eq!(device.memory_type.as_deref(), Some("DDR4"));
        assert_eq!(device.form_factor.as_deref(), Some("DIMM"));
        assert_eq!(device.manufacturer.as_deref(), Some("ACME"));
        assert_eq!(device.serial.as_deref(), Some("SN123"));
        assert_eq!(device.part_number.as_deref(), Some("PART-42"));
    }

    #[test]
    fn parses_empty_memory_slots() {
        let mut data = vec![0u8; 0x28];
        data[0x10] = 1;
        data[0x11] = 2;
        let strings = ["DIMM_B1", "BANK 1"];
        let device = parse_memory_device(&data, &strings).unwrap();
        assert!(!device.is_populated);
        assert_eq!(device.size_bytes, None);
        assert_eq!(device.locator.as_deref(), Some("DIMM_B1"));
        assert_eq!(device.bank.as_deref(), Some("BANK 1"));
    }

    #[test]
    fn maps_known_enum_values() {
        assert_eq!(form_factor(9).as_deref(), Some("DIMM"));
        assert_eq!(memory_type(34).as_deref(), Some("DDR5"));
        assert_eq!(form_factor(0), None);
    }
}
