mod details;
mod table;

use std::collections::HashMap;
use std::ffi::OsString;
use std::net::IpAddr;
use std::sync::Mutex;

use crate::network::refresh_networks_addresses;
use crate::{Error, NetworkData, Route};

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
    routes_cache: Mutex<Option<Vec<Route>>>,
    dns_cache: Mutex<Option<Vec<IpAddr>>>,
}

impl NetworksInner {
    pub(crate) fn new() -> Result<Self, Error> {
        Ok(Self {
            interfaces: HashMap::new(),
            routes_cache: Mutex::new(None),
            dns_cache: Mutex::new(None),
        })
    }

    pub(crate) fn list(&self) -> &HashMap<OsString, NetworkData> {
        &self.interfaces
    }

    /// Routes cached until the next refresh; the first call runs the query.
    pub(crate) fn routes_cached(&self) -> Vec<Route> {
        if let Ok(guard) = self.routes_cache.lock()
            && let Some(routes) = guard.as_ref()
        {
            return routes.clone();
        }
        let routes = details::routes();
        if let Ok(mut guard) = self.routes_cache.lock() {
            *guard = Some(routes.clone());
        }
        routes
    }

    /// DNS servers cached until the next refresh; the first call runs the query.
    pub(crate) fn dns_servers_cached(&self) -> Vec<IpAddr> {
        if let Ok(guard) = self.dns_cache.lock()
            && let Some(servers) = guard.as_ref()
        {
            return servers.clone();
        }
        let servers = details::dns_servers();
        if let Ok(mut guard) = self.dns_cache.lock() {
            *guard = Some(servers.clone());
        }
        servers
    }

    fn clear_caches(&self) {
        if let Ok(mut routes) = self.routes_cache.lock() {
            *routes = None;
        }
        if let Ok(mut dns) = self.dns_cache.lock() {
            *dns = None;
        }
    }

    pub(crate) fn refresh(&mut self, remove_not_listed_interfaces: bool) {
        self.clear_caches();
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
