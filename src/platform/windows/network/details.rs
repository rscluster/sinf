use std::net::IpAddr;

use crate::sys::ffi::network::dns_servers as ffi_dns_servers;
use crate::sys::ffi::network_details;
use crate::sys::parallel;
use crate::{Connection, Neighbor, Route};

pub(crate) fn routes() -> Vec<Route> {
    let (ipv4, ipv6) = parallel::join(network_details::routes_v4, network_details::routes_v6);
    let mut routes = ipv4;
    routes.extend(ipv6);
    routes
}

pub(crate) fn dns_servers() -> Vec<IpAddr> {
    ffi_dns_servers()
}

pub(crate) fn connections() -> Vec<Connection> {
    let sources = parallel::map(
        vec![
            network_details::tcp_connections_v4 as fn() -> Vec<Connection>,
            network_details::tcp_connections_v6,
            network_details::udp_connections_v4,
            network_details::udp_connections_v6,
        ],
        |source| source(),
    );
    sources.into_iter().flatten().collect()
}

pub(crate) fn neighbors() -> Vec<Neighbor> {
    let (ipv4, ipv6) = parallel::join(network_details::neighbors_v4, network_details::neighbors_v6);
    let mut neighbors = ipv4;
    neighbors.extend(ipv6);
    neighbors
}
