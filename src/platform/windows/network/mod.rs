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

fn refresh_wireless(interfaces: &mut HashMap<OsString, NetworkData>) {
    use std::collections::HashMap;

    use crate::sys::ffi::network::interface_rows;
    use crate::sys::ffi::wireless::wireless_interfaces;

    let Some(rows) = interface_rows() else {
        return;
    };
    let names: HashMap<_, _> = rows.into_iter().map(|row| (row.guid, row.name)).collect();

    for interface in interfaces.values_mut() {
        interface.inner.wireless = None;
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
        refresh_from_table(&mut self.interfaces, remove_not_listed_interfaces);
        refresh_networks_addresses(&mut self.interfaces);
        refresh_wireless(&mut self.interfaces);
    }
}
