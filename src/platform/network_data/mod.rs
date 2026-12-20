mod counters;
mod snapshot;

pub(crate) use self::snapshot::NetworkSnapshot;

use self::counters::NetworkCounters;
use crate::{InterfaceOperationalState, IpNetwork, LinkDuplex, MacAddr, WirelessInfo};

/// Link-level details and low-level interface counters.
#[derive(Clone, Copy, Default)]
pub(crate) struct LinkDetails {
    pub(crate) duplex: Option<LinkDuplex>,
    pub(crate) carrier: Option<bool>,
    pub(crate) carrier_changes: Option<u64>,
    pub(crate) rx_dropped: u64,
    pub(crate) tx_dropped: u64,
    pub(crate) rx_multicast: u64,
    pub(crate) tx_multicast: u64,
    pub(crate) collisions: u64,
    pub(crate) rx_fifo_errors: u64,
    pub(crate) tx_fifo_errors: u64,
}

/// Shared network interface state used by every backend.
pub(crate) struct NetworkDataInner {
    counters: NetworkCounters,
    pub(crate) mac_addr: MacAddr,
    pub(crate) ip_networks: Vec<IpNetwork>,
    pub(crate) mtu: u64,
    pub(crate) transmit_link_speed: Option<u64>,
    pub(crate) receive_link_speed: Option<u64>,
    pub(crate) operational_state: InterfaceOperationalState,
    #[allow(dead_code)] // Only read by the Linux/Android and Windows backends.
    pub(crate) wireless: Option<WirelessInfo>,
    link_details: LinkDetails,
    pub(crate) updated: bool,
}

impl NetworkDataInner {
    #[cfg(not(any(target_os = "ios", target_os = "freebsd", target_os = "netbsd")))]
    pub(crate) fn new(
        snapshot: NetworkSnapshot,
        mtu: u64,
        transmit_link_speed: Option<u64>,
        receive_link_speed: Option<u64>,
        operational_state: InterfaceOperationalState,
    ) -> Self {
        Self {
            counters: NetworkCounters::new(snapshot, snapshot),
            mac_addr: MacAddr::UNSPECIFIED,
            ip_networks: Vec::new(),
            mtu,
            transmit_link_speed,
            receive_link_speed,
            operational_state,
            wireless: None,
            link_details: LinkDetails::default(),
            updated: true,
        }
    }

    #[cfg(any(target_os = "freebsd", target_os = "netbsd"))]
    pub(crate) fn new_with_zero_history(
        snapshot: NetworkSnapshot,
        mtu: u64,
        transmit_link_speed: Option<u64>,
        receive_link_speed: Option<u64>,
        operational_state: InterfaceOperationalState,
    ) -> Self {
        Self {
            counters: NetworkCounters::new(snapshot, NetworkSnapshot::default()),
            mac_addr: MacAddr::UNSPECIFIED,
            ip_networks: Vec::new(),
            mtu,
            transmit_link_speed,
            receive_link_speed,
            operational_state,
            wireless: None,
            link_details: LinkDetails::default(),
            updated: true,
        }
    }

    #[cfg(target_os = "macos")]
    pub(crate) fn update_metadata(
        &mut self,
        mtu: u64,
        transmit_link_speed: Option<u64>,
        receive_link_speed: Option<u64>,
        operational_state: InterfaceOperationalState,
    ) {
        self.mtu = mtu;
        self.transmit_link_speed = transmit_link_speed;
        self.receive_link_speed = receive_link_speed;
        self.operational_state = operational_state;
        self.updated = true;
    }

    #[cfg(not(target_os = "ios"))]
    pub(crate) fn update(
        &mut self,
        snapshot: NetworkSnapshot,
        mtu: u64,
        transmit_link_speed: Option<u64>,
        receive_link_speed: Option<u64>,
        operational_state: InterfaceOperationalState,
    ) {
        self.counters.update(snapshot);
        self.mtu = mtu;
        self.transmit_link_speed = transmit_link_speed;
        self.receive_link_speed = receive_link_speed;
        self.operational_state = operational_state;
        self.updated = true;
    }

    #[cfg(any(
        target_os = "linux",
        target_os = "android",
        target_os = "macos",
        windows
    ))]
    pub(crate) fn set_link_details(&mut self, link_details: LinkDetails) {
        self.link_details = link_details;
    }

    pub(crate) fn received(&self) -> u64 {
        self.counters.received()
    }

    pub(crate) fn total_received(&self) -> u64 {
        self.counters.current.received
    }

    pub(crate) fn transmitted(&self) -> u64 {
        self.counters.transmitted()
    }

    pub(crate) fn total_transmitted(&self) -> u64 {
        self.counters.current.transmitted
    }

    pub(crate) fn packets_received(&self) -> u64 {
        self.counters.packets_received()
    }

    pub(crate) fn total_packets_received(&self) -> u64 {
        self.counters.current.packets_received
    }

    pub(crate) fn packets_transmitted(&self) -> u64 {
        self.counters.packets_transmitted()
    }

    pub(crate) fn total_packets_transmitted(&self) -> u64 {
        self.counters.current.packets_transmitted
    }

    pub(crate) fn errors_on_received(&self) -> u64 {
        self.counters.errors_received()
    }

    pub(crate) fn total_errors_on_received(&self) -> u64 {
        self.counters.current.errors_received
    }

    pub(crate) fn errors_on_transmitted(&self) -> u64 {
        self.counters.errors_transmitted()
    }

    pub(crate) fn total_errors_on_transmitted(&self) -> u64 {
        self.counters.current.errors_transmitted
    }

    pub(crate) fn mac_address(&self) -> MacAddr {
        self.mac_addr
    }

    pub(crate) fn ip_networks(&self) -> &[IpNetwork] {
        &self.ip_networks
    }

    pub(crate) fn mtu(&self) -> u64 {
        self.mtu
    }

    pub(crate) fn transmit_link_speed(&self) -> Option<u64> {
        self.transmit_link_speed
    }

    pub(crate) fn receive_link_speed(&self) -> Option<u64> {
        self.receive_link_speed
    }

    pub(crate) fn operational_state(&self) -> InterfaceOperationalState {
        self.operational_state
    }

    pub(crate) fn duplex(&self) -> Option<LinkDuplex> {
        self.link_details.duplex
    }

    pub(crate) fn carrier(&self) -> Option<bool> {
        self.link_details.carrier
    }

    pub(crate) fn carrier_changes(&self) -> Option<u64> {
        self.link_details.carrier_changes
    }

    pub(crate) fn rx_dropped(&self) -> u64 {
        self.link_details.rx_dropped
    }

    pub(crate) fn tx_dropped(&self) -> u64 {
        self.link_details.tx_dropped
    }

    pub(crate) fn rx_multicast(&self) -> u64 {
        self.link_details.rx_multicast
    }

    pub(crate) fn tx_multicast(&self) -> u64 {
        self.link_details.tx_multicast
    }

    pub(crate) fn collisions(&self) -> u64 {
        self.link_details.collisions
    }

    pub(crate) fn rx_fifo_errors(&self) -> u64 {
        self.link_details.rx_fifo_errors
    }

    pub(crate) fn tx_fifo_errors(&self) -> u64 {
        self.link_details.tx_fifo_errors
    }

    #[allow(dead_code)] // Only called by the Linux/Android and Windows backends.
    pub(crate) fn wireless(&self) -> Option<WirelessInfo> {
        self.wireless.clone()
    }
}
