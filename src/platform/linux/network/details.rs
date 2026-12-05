use std::fs;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

use crate::{Connection, Route};

fn read(path: &str) -> Option<String> {
    fs::read_to_string(path).ok()
}

fn ipv4_from_hex(value: &str) -> Option<IpAddr> {
    let value = u32::from_str_radix(value, 16).ok()?;
    Some(IpAddr::V4(Ipv4Addr::from(value.to_le_bytes())))
}

fn ipv6_from_hex_words(value: &str) -> Option<IpAddr> {
    if value.len() != 32 {
        return None;
    }
    let mut bytes = [0u8; 16];
    for (index, chunk) in value.as_bytes().chunks(8).enumerate() {
        let chunk = std::str::from_utf8(chunk).ok()?;
        let value = u32::from_str_radix(chunk, 16).ok()?;
        bytes[index * 4..index * 4 + 4].copy_from_slice(&value.to_le_bytes());
    }
    Some(IpAddr::V6(Ipv6Addr::from(bytes)))
}

fn ipv6_from_hex_network(value: &str) -> Option<IpAddr> {
    if value.len() != 32 {
        return None;
    }
    let mut bytes = [0u8; 16];
    for (index, chunk) in value.as_bytes().chunks(2).enumerate() {
        bytes[index] = u8::from_str_radix(std::str::from_utf8(chunk).ok()?, 16).ok()?;
    }
    Some(IpAddr::V6(Ipv6Addr::from(bytes)))
}

fn ipv4_routes() -> Vec<Route> {
    let Some(content) = read("/proc/net/route") else {
        return Vec::new();
    };
    let mut routes = Vec::new();
    for line in content.lines().skip(1) {
        let fields = line.split_whitespace().collect::<Vec<_>>();
        if fields.len() < 8 {
            continue;
        }
        let (Some(destination), Some(gateway)) =
            (ipv4_from_hex(fields[1]), ipv4_from_hex(fields[2]))
        else {
            continue;
        };
        routes.push(Route {
            interface: fields[0].to_owned(),
            destination,
            gateway,
            flags: u32::from_str_radix(fields[3], 16).unwrap_or(0),
            metric: fields.get(6).and_then(|value| value.parse().ok()),
            prefix_length: u32::from_str_radix(fields[7], 16)
                .ok()
                .map(|mask| mask.count_ones() as u8),
        });
    }
    routes
}

fn ipv6_routes() -> Vec<Route> {
    let Some(content) = read("/proc/net/ipv6_route") else {
        return Vec::new();
    };
    let mut routes = Vec::new();
    for line in content.lines() {
        let fields = line.split_whitespace().collect::<Vec<_>>();
        if fields.len() < 10 {
            continue;
        }
        let (Some(destination), Some(gateway)) = (
            ipv6_from_hex_network(fields[0]),
            ipv6_from_hex_network(fields[4]),
        ) else {
            continue;
        };
        routes.push(Route {
            interface: fields[9].to_owned(),
            destination,
            gateway,
            flags: u32::from_str_radix(fields[8], 16).unwrap_or(0),
            metric: u32::from_str_radix(fields[5], 16).ok(),
            prefix_length: u8::from_str_radix(fields[1], 16).ok(),
        });
    }
    routes
}

#[cfg(feature = "multithread")]
fn route_sections() -> (Vec<Route>, Vec<Route>) {
    rayon::join(ipv4_routes, ipv6_routes)
}

#[cfg(not(feature = "multithread"))]
fn route_sections() -> (Vec<Route>, Vec<Route>) {
    (ipv4_routes(), ipv6_routes())
}

pub(crate) fn routes() -> Vec<Route> {
    let (mut routes, ipv6) = route_sections();
    routes.extend(ipv6);
    routes
}

pub(crate) fn dns_servers() -> Vec<IpAddr> {
    let Some(content) = read("/etc/resolv.conf") else {
        return Vec::new();
    };
    content
        .lines()
        .filter_map(|line| {
            let mut parts = line.split_whitespace();
            (parts.next()? == "nameserver")
                .then(|| parts.next()?.parse().ok())
                .flatten()
        })
        .collect()
}

fn state_name(state: &str) -> String {
    match state {
        "01" => "ESTABLISHED",
        "02" => "SYN_SENT",
        "03" => "SYN_RECV",
        "04" => "FIN_WAIT1",
        "05" => "FIN_WAIT2",
        "06" => "TIME_WAIT",
        "07" => "CLOSE",
        "08" => "CLOSE_WAIT",
        "09" => "LAST_ACK",
        "0A" => "LISTEN",
        "0B" => "CLOSING",
        "0C" => "NEW_SYN_RECV",
        _ => return format!("0x{state}"),
    }
    .to_owned()
}

fn socket_address(value: &str, ipv6: bool) -> Option<String> {
    let (address, port) = value.split_once(':')?;
    let address = if ipv6 {
        ipv6_from_hex_words(address)?
    } else {
        ipv4_from_hex(address)?
    };
    let port = u16::from_str_radix(port, 16).ok()?;
    Some(match address {
        IpAddr::V4(address) => format!("{address}:{port}"),
        IpAddr::V6(address) => format!("[{address}]:{port}"),
    })
}

fn connections_from(path: &str, protocol: &str, ipv6: bool) -> Vec<Connection> {
    let mut output = Vec::new();
    let Some(content) = read(path) else {
        return output;
    };
    for line in content.lines().skip(1) {
        let fields = line.split_whitespace().collect::<Vec<_>>();
        if fields.len() < 10 {
            continue;
        }
        let (Some(local_address), Some(remote_address)) = (
            socket_address(fields[1], ipv6),
            socket_address(fields[2], ipv6),
        ) else {
            continue;
        };
        let Ok(inode) = fields[9].parse::<u64>() else {
            continue;
        };
        let state = if protocol.starts_with("udp") && fields[3] == "07" {
            "UNCONN".to_owned()
        } else {
            state_name(fields[3])
        };
        output.push(Connection {
            protocol: protocol.to_owned(),
            local_address,
            remote_address,
            state,
            inode,
            uid: fields.get(7).and_then(|value| value.parse().ok()),
        });
    }
    output
}

fn unix_connections(path: &str) -> Vec<Connection> {
    let mut output = Vec::new();
    let Some(content) = read(path) else {
        return output;
    };
    for line in content.lines().skip(1) {
        let fields = line.split_whitespace().collect::<Vec<_>>();
        if fields.len() < 7 {
            continue;
        }
        let Ok(inode) = fields[6].parse::<u64>() else {
            continue;
        };
        let state = match fields[5] {
            "01" => "UNCONNECTED",
            "02" => "CONNECTING",
            "03" => "CONNECTED",
            "04" => "DISCONNECTING",
            _ => "UNKNOWN",
        };
        output.push(Connection {
            protocol: "unix".to_owned(),
            local_address: fields.get(7).copied().unwrap_or("(unnamed)").to_owned(),
            remote_address: String::new(),
            state: state.to_owned(),
            inode,
            uid: None,
        });
    }
    output
}

#[derive(Clone, Copy)]
enum SocketSource {
    Inet {
        path: &'static str,
        protocol: &'static str,
        ipv6: bool,
    },
    Unix {
        path: &'static str,
    },
}

const SOCKET_SOURCES: [SocketSource; 5] = [
    SocketSource::Inet {
        path: "/proc/net/tcp",
        protocol: "tcp",
        ipv6: false,
    },
    SocketSource::Inet {
        path: "/proc/net/tcp6",
        protocol: "tcp6",
        ipv6: true,
    },
    SocketSource::Inet {
        path: "/proc/net/udp",
        protocol: "udp",
        ipv6: false,
    },
    SocketSource::Inet {
        path: "/proc/net/udp6",
        protocol: "udp6",
        ipv6: true,
    },
    SocketSource::Unix {
        path: "/proc/net/unix",
    },
];

fn parse_socket_source(source: SocketSource) -> Vec<Connection> {
    match source {
        SocketSource::Inet {
            path,
            protocol,
            ipv6,
        } => connections_from(path, protocol, ipv6),
        SocketSource::Unix { path } => unix_connections(path),
    }
}

pub(crate) fn connections() -> Vec<Connection> {
    #[cfg(feature = "multithread")]
    use rayon::iter::ParallelIterator;

    let parts: Vec<Vec<Connection>> = crate::support::utils::into_iter(SOCKET_SOURCES.as_slice())
        .map(|source| parse_socket_source(*source))
        .collect();
    parts.into_iter().flatten().collect()
}
