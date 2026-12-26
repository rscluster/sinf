use std::collections::{HashMap, hash_map};
use std::ffi::OsString;

use crate::NetworkData;
use crate::platform::network_data::{LinkDetails, NetworkDataInner, NetworkSnapshot};
use crate::sys::ffi::network::InterfaceRow;
#[cfg(feature = "hardware")]
use crate::sys::ffi::network::interface_rows;

fn link_speed(value: u64) -> Option<u64> {
    (value != 0).then_some(value)
}

fn link_details(row: &InterfaceRow) -> LinkDetails {
    LinkDetails {
        carrier: row.carrier,
        rx_dropped: row.in_discards,
        tx_dropped: row.out_discards,
        ..LinkDetails::default()
    }
}

fn snapshot(row: &InterfaceRow) -> NetworkSnapshot {
    NetworkSnapshot::new(
        row.in_octets,
        row.out_octets,
        row.in_packets,
        row.out_packets,
        row.in_errors,
        row.out_errors,
    )
}

/// Returns the interfaces that survive the same hardware/duplicate filter
/// used by `Networks`.
#[cfg(feature = "hardware")]
pub(crate) fn hardware_interfaces() -> Vec<(OsString, windows::core::GUID)> {
    let Some(rows) = interface_rows() else {
        return Vec::new();
    };

    let mut groups: HashMap<Vec<u16>, usize> = HashMap::new();
    let mut indexes = Vec::new();
    for (index, row) in rows.iter().enumerate() {
        if (row.transmit_link_speed == 0 && row.receive_link_speed == 0)
            || !row.connected
            || row.physical_address_length == 0
        {
            continue;
        }
        let count = groups.entry(row.id.clone()).or_insert(0);
        *count += 1;
        if *count == 1 {
            indexes.push((index, row.id.clone()));
        }
    }

    indexes
        .into_iter()
        .filter(|(_, id)| groups.get(id).is_some_and(|count| *count == 1))
        .map(|(index, _)| {
            let row = &rows[index];
            (row.name.clone(), row.guid)
        })
        .collect()
}

pub(super) fn refresh_from_table(
    interfaces: &mut HashMap<OsString, NetworkData>,
    rows: Option<&[InterfaceRow]>,
    remove_not_listed_interfaces: bool,
) {
    let Some(rows) = rows else {
        return;
    };

    for data in interfaces.values_mut() {
        data.inner.updated = false;
    }

    // Software interfaces must be filtered out so that only hardware interfaces remain.
    let mut groups: HashMap<Vec<u16>, usize> = HashMap::new();
    let mut indexes = Vec::new();
    for (index, row) in rows.iter().enumerate() {
        if (row.transmit_link_speed == 0 && row.receive_link_speed == 0)
            || !row.connected
            || row.physical_address_length == 0
        {
            continue;
        }
        let count = groups.entry(row.id.clone()).or_insert(0);
        *count += 1;
        if *count == 1 {
            indexes.push((index, row.id.clone()));
        }
    }

    for (index, id) in indexes {
        if groups.get(&id).is_some_and(|count| *count > 1) {
            continue;
        }
        let row = &rows[index];
        let snapshot = snapshot(row);
        let mtu = row.mtu as u64;
        let transmit_link_speed = link_speed(row.transmit_link_speed);
        let receive_link_speed = link_speed(row.receive_link_speed);
        let operational_state = row.oper_status;
        let details = link_details(row);

        match interfaces.entry(row.name.clone()) {
            hash_map::Entry::Occupied(mut entry) => {
                entry.get_mut().inner.update(
                    snapshot,
                    mtu,
                    transmit_link_speed,
                    receive_link_speed,
                    operational_state,
                );
                entry.get_mut().inner.set_link_details(details);
            }
            hash_map::Entry::Vacant(entry) => {
                let mut inner = NetworkDataInner::new(
                    snapshot,
                    mtu,
                    transmit_link_speed,
                    receive_link_speed,
                    operational_state,
                );
                inner.set_link_details(details);
                entry.insert(NetworkData { inner });
            }
        }
    }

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
