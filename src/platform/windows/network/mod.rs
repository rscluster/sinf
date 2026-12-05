mod table;

use std::collections::HashMap;
use std::ffi::OsString;

use crate::network::refresh_networks_addresses;
use crate::{Error, NetworkData};

use self::table::refresh_from_table;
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
    }
}
