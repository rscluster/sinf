use std::collections::{HashMap, hash_map};
use std::ffi::OsString;
use std::fs::File;
use std::io::Read;
use std::path::Path;

use crate::platform::network_data::{LinkDetails, NetworkDataInner, NetworkSnapshot};
use crate::{InterfaceOperationalState, LinkDuplex, NetworkData};

fn read<P: AsRef<Path>>(parent: P, path: &str, data: &mut [u8]) -> u64 {
    if let Ok(mut file) = File::open(parent.as_ref().join(path))
        && let Ok(size) = file.read(data)
    {
        let mut i = 0;
        let mut value = 0;

        while i < size && i < data.len() && data[i].is_ascii_digit() {
            value *= 10;
            value += (data[i] - b'0') as u64;
            i += 1;
        }
        return value;
    }
    0
}

fn read_optional_u64<P: AsRef<Path>>(parent: P, path: &str, data: &mut [u8]) -> Option<u64> {
    if let Ok(mut file) = File::open(parent.as_ref().join(path))
        && let Ok(size) = file.read(data)
    {
        let mut i = 0;
        let mut value: u64 = 0;
        let mut found = false;

        while i < size && i < data.len() && data[i].is_ascii_digit() {
            value = value
                .checked_mul(10)?
                .checked_add((data[i] - b'0') as u64)?;
            i += 1;
            found = true;
        }
        if found {
            return Some(value);
        }
    }
    None
}

fn parse_duplex(data: &[u8]) -> Option<LinkDuplex> {
    match data.trim_ascii() {
        b"full" => Some(LinkDuplex::Full),
        b"half" => Some(LinkDuplex::Half),
        _ => None,
    }
}

fn parse_carrier(data: &[u8]) -> Option<bool> {
    match data.trim_ascii() {
        b"1" => Some(true),
        b"0" => Some(false),
        _ => None,
    }
}

fn read_signed<P: AsRef<Path>>(parent: P, path: &str, data: &mut [u8]) -> i64 {
    if let Ok(mut file) = File::open(parent.as_ref().join(path))
        && let Ok(size) = file.read(data)
    {
        let mut i = 0;
        let mut value = 0;

        let negative = i < size && data[i] == b'-';
        if negative {
            i += 1;
        }

        while i < size && i < data.len() && data[i].is_ascii_digit() {
            value *= 10;
            value += (data[i] - b'0') as i64;
            i += 1;
        }
        return if negative { -value } else { value };
    }
    i64::MIN
}

// Clears and refills the buffer, so its length is the length of the value read.
fn read_str<'data, P: AsRef<Path>>(parent: P, path: &str, data: &'data mut Vec<u8>) -> &'data [u8] {
    data.clear();
    if let Ok(mut file) = File::open(parent.as_ref().join(path))
        && let Ok(size) = file.read_to_end(data)
    {
        &data[..size]
    } else {
        b""
    }
}

pub(super) fn refresh_networks_list_from_sysfs(
    interfaces: &mut HashMap<OsString, NetworkData>,
    remove_not_listed_interfaces: bool,
    sysfs_net: &Path,
) {
    if let Ok(dir) = std::fs::read_dir(sysfs_net) {
        // `ilog10` gives the number of digits minus one; the extra +1 is for the newline.
        let mut num_buf = [0u8; u64::MAX.ilog(10) as usize + 2];
        let mut str_buf = Vec::with_capacity(32);

        for stats in interfaces.values_mut() {
            stats.inner.updated = false;
        }

        for entry in dir.flatten() {
            let link_speed = match read_signed(entry.path(), "speed", &mut num_buf) {
                ..0 => None,
                speed => Some(speed as u64 * 1_000_000),
            };

            let parent = &entry.path().join("statistics");
            let entry_path = &entry.path();

            let snapshot = NetworkSnapshot::new(
                read(parent, "rx_bytes", &mut num_buf),
                read(parent, "tx_bytes", &mut num_buf),
                read(parent, "rx_packets", &mut num_buf),
                read(parent, "tx_packets", &mut num_buf),
                read(parent, "rx_errors", &mut num_buf),
                read(parent, "tx_errors", &mut num_buf),
            );
            let mtu = read(entry_path, "mtu", &mut num_buf);

            let operational_state = InterfaceOperationalState::from_data(
                read_str(entry_path, "operstate", &mut str_buf).trim_ascii(),
            );
            let duplex = parse_duplex(read_str(entry_path, "duplex", &mut str_buf));
            let carrier = parse_carrier(read_str(entry_path, "carrier", &mut str_buf));
            let carrier_changes = read_optional_u64(entry_path, "carrier_changes", &mut num_buf);
            let link_details = LinkDetails {
                duplex,
                carrier,
                carrier_changes,
                rx_dropped: read(parent, "rx_dropped", &mut num_buf),
                tx_dropped: read(parent, "tx_dropped", &mut num_buf),
                rx_multicast: read(parent, "rx_multicast", &mut num_buf),
                tx_multicast: read(parent, "tx_multicast", &mut num_buf),
                collisions: read(parent, "collisions", &mut num_buf),
                rx_fifo_errors: read(parent, "rx_fifo_errors", &mut num_buf),
                tx_fifo_errors: read(parent, "tx_fifo_errors", &mut num_buf),
            };

            match interfaces.entry(entry.file_name()) {
                hash_map::Entry::Occupied(mut entry) => {
                    let inner = &mut entry.get_mut().inner;
                    inner.update(snapshot, mtu, link_speed, link_speed, operational_state);
                    inner.set_link_details(link_details);
                }
                hash_map::Entry::Vacant(entry) => {
                    let mut inner = NetworkDataInner::new(
                        snapshot,
                        mtu,
                        link_speed,
                        link_speed,
                        operational_state,
                    );
                    inner.set_link_details(link_details);
                    entry.insert(NetworkData { inner });
                }
            }
        }
    }
    // This is done here because the `refresh_networks_list_remove_interface` test verifies it.
    if remove_not_listed_interfaces {
        interfaces.retain(|_, interface| {
            if !interface.inner.updated {
                return false;
            }
            interface.inner.updated = false;
            true
        });
    } else {
        for interface in interfaces.values_mut() {
            interface.inner.updated = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_duplex_values() {
        assert_eq!(parse_duplex(b"full\n"), Some(LinkDuplex::Full));
        assert_eq!(parse_duplex(b"half\n"), Some(LinkDuplex::Half));
        assert_eq!(parse_duplex(b"unknown\n"), None);
        assert_eq!(parse_duplex(b""), None);
    }

    #[test]
    fn parse_carrier_values() {
        assert_eq!(parse_carrier(b"1\n"), Some(true));
        assert_eq!(parse_carrier(b"0\n"), Some(false));
        assert_eq!(parse_carrier(b"2\n"), None);
        assert_eq!(parse_carrier(b""), None);
    }
}
