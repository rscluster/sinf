mod details;
mod table;

use std::collections::HashMap;
use std::ffi::OsString;

use crate::network::refresh_networks_addresses;
use crate::{Error, NetworkData};

pub(crate) use self::details::{connections, dns_servers, neighbors, routes};
#[cfg(feature = "hardware")]
pub(crate) use self::table::hardware_interfaces;
use self::table::refresh_from_table;

fn refresh_wireless(
    interfaces: &mut HashMap<OsString, NetworkData>,
    rows: Option<&[crate::sys::ffi::network::InterfaceRow]>,
) {
    use crate::sys::ffi::wireless::wireless_interfaces;

    let Some(rows) = rows else {
        return;
    };
    let has_wireless_adapter = rows.iter().any(|row| row.is_wireless());
    let names: HashMap<_, _> = if has_wireless_adapter {
        rows.iter()
            .map(|row| (row.guid, row.name.clone()))
            .collect()
    } else {
        HashMap::new()
    };

    for interface in interfaces.values_mut() {
        interface.inner.wireless = None;
    }
    // Opening the WLAN API costs a few milliseconds on servers/VMs without a
    // Wi-Fi adapter; skip it when the interface table has no 802.11 rows.
    if !has_wireless_adapter {
        return;
    }
    for row in wireless_interfaces() {
        if let Some(name) = names.get(&row.guid)
            && let Some(interface) = interfaces.get_mut(name)
        {
            interface.inner.wireless = Some(row.info);
        }
    }
}
pub(crate) use crate::platform::network_data::NetworkDataInner;

pub(crate) struct NetworksInner {
    pub(crate) interfaces: HashMap<OsString, NetworkData>,
}

impl NetworksInner {
    pub(crate) fn new() -> Result<Self, Error> {
        Ok(Self {
            interfaces: HashMap::new(),
        })
    }

    pub(crate) fn list(&self) -> &HashMap<OsString, NetworkData> {
        &self.interfaces
    }

    pub(crate) fn refresh(&mut self, remove_not_listed_interfaces: bool) {
        // GetIfTable2 is read once and shared by the table and WLAN steps.
        let rows = crate::sys::ffi::network::interface_rows();
        refresh_from_table(
            &mut self.interfaces,
            rows.as_deref(),
            remove_not_listed_interfaces,
        );
        if let Some(rows) = rows.as_deref() {
            refresh_networks_addresses(&mut self.interfaces, rows);
        }
        refresh_wireless(&mut self.interfaces, rows.as_deref());
    }
}
