use crate::sys::ffi::{SMBIOSType, read_struct};

/// Parses the SMBIOS table to retrieve the structure with the given type number.
pub(crate) fn parse_smbios_raw(table: &[u8], number: u8) -> Option<(&[u8], Vec<&str>)> {
    let mut offset = 0;
    while offset + 1 < table.len() {
        let kind = table[offset];
        let length = table[offset + 1] as usize;
        if length < 2 || offset + length > table.len() {
            return None;
        }
        let strings_start = offset + length;
        let strings_end = find_strings_end(table, strings_start)?;

        if kind == number {
            return Some((
                &table[offset..offset + length],
                parse_strings(&table[strings_start..strings_end]),
            ));
        }

        offset = strings_end + 2;
    }
    None
}

pub(crate) fn parse_smbios<T: SMBIOSType>(table: &[u8], number: u8) -> Option<(T, Vec<&str>)> {
    let (data, strings) = parse_smbios_raw(table, number)?;
    let info: T = read_struct(data)?;
    Some((info, strings))
}

#[cfg(feature = "hardware")]
pub(crate) fn parse_smbios_all(table: &[u8], number: u8) -> Vec<(&[u8], Vec<&str>)> {
    let mut entries = Vec::new();
    let mut offset = 0;
    while offset + 1 < table.len() {
        let kind = table[offset];
        let length = table[offset + 1] as usize;
        if length < 2 || offset + length > table.len() {
            break;
        }
        let strings_start = offset + length;
        let Some(strings_end) = find_strings_end(table, strings_start) else {
            break;
        };
        if kind == number {
            entries.push((
                &table[offset..offset + length],
                parse_strings(&table[strings_start..strings_end]),
            ));
        }
        offset = strings_end + 2;
    }
    entries
}

pub(crate) fn string_value(strings: &[&str], index: u8) -> Option<String> {
    if index == 0 {
        return None;
    }
    strings.get(index as usize - 1).copied().map(str::to_string)
}

fn find_strings_end(table: &[u8], start: usize) -> Option<usize> {
    let mut i = start;
    while i + 1 < table.len() {
        if table[i] == 0 && table[i + 1] == 0 {
            return Some(i);
        }
        i += 1;
    }
    None
}

fn parse_strings(data: &[u8]) -> Vec<&str> {
    // SMBIOS 3 requires UTF-8, but some virtual machines return non-compliant data.
    data.split(|&byte| byte == 0)
        .filter_map(|value| std::str::from_utf8(value).ok())
        .take_while(|value| !value.is_empty())
        .collect()
}
