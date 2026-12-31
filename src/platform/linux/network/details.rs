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

fn state_name(state: &str) -> &'static str {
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
        _ => "",
    }
}

fn state_string(state: &str, udp: bool) -> String {
    if udp && state == "07" {
        return "UNCONN".to_owned();
    }
    let name = state_name(state);
    if name.is_empty() {
        format!("0x{state}")
    } else {
        name.to_owned()
    }
}

fn socket_address(value: &str, ipv6: bool) -> Option<String> {
    let (address, port) = value.split_once(':')?;
    let address = if ipv6 {
        ipv6_from_hex_words(address)?
    } else {
        ipv4_from_hex(address)?
    };
    let port = u16::from_str_radix(port, 16).ok()?;
    let mut out = String::with_capacity(if ipv6 { 48 } else { 21 });
    match address {
        IpAddr::V4(address) => {
            use std::fmt::Write;
            let _ = write!(out, "{address}:{port}");
        }
        IpAddr::V6(address) => {
            use std::fmt::Write;
            let _ = write!(out, "[{address}]:{port}");
        }
    }
    Some(out)
}

fn connections_from(path: &str, protocol: &str, ipv6: bool) -> Vec<Connection> {
    let Some(content) = read(path) else {
        return Vec::new();
    };
    let udp = protocol.starts_with("udp");
    let mut output = Vec::with_capacity(content.len() / 80);
    for line in content.lines().skip(1) {
        let mut fields = line.split_whitespace();
        let Some(_sl) = fields.next() else {
            continue;
        };
        let Some(local) = fields.next() else {
            continue;
        };
        let Some(remote) = fields.next() else {
            continue;
        };
        let Some(state) = fields.next() else {
            continue;
        };
        // Skip tx_queue:rx_queue, tr:tm->when and retrnsmt.
        if fields.nth(2).is_none() {
            continue;
        }
        let uid = fields.next().and_then(|value| value.parse().ok());
        let _timeout = fields.next();
        let Some(inode) = fields.next().and_then(|value| value.parse::<u64>().ok()) else {
            continue;
        };
        let (Some(local_address), Some(remote_address)) =
            (socket_address(local, ipv6), socket_address(remote, ipv6))
        else {
            continue;
        };
        output.push(Connection {
            protocol: protocol.to_owned(),
            local_address,
            remote_address,
            state: state_string(state, udp),
            inode,
            uid,
        });
    }
    output
}

fn unix_connections(path: &str) -> Vec<Connection> {
    let Some(content) = read(path) else {
        return Vec::new();
    };
    let mut output = Vec::with_capacity(content.len() / 80);
    for line in content.lines().skip(1) {
        let mut fields = line.split_whitespace();
        // Skip Num, RefCount, Protocol, Flags and Type.
        if fields.nth(4).is_none() {
            continue;
        }
        let Some(state) = fields.next() else {
            continue;
        };
        let Some(inode) = fields.next().and_then(|value| value.parse::<u64>().ok()) else {
            continue;
        };
        let local_address = fields.next().unwrap_or("(unnamed)");
        let state = match state {
            "01" => "UNCONNECTED",
            "02" => "CONNECTING",
            "03" => "CONNECTED",
            "04" => "DISCONNECTING",
            _ => "UNKNOWN",
        };
        output.push(Connection {
            protocol: "unix".to_owned(),
            local_address: local_address.to_owned(),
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
    // Each `/proc/net/*` source is independent; parsing them concurrently
    // hides the slow kernel seq_file reads on Linux while keeping the exact
    // source order (and therefore the result order) unchanged.
    let parts: Vec<Vec<Connection>> = std::thread::scope(|scope| {
        let handles: Vec<_> = SOCKET_SOURCES
            .iter()
            .map(|source| {
                let source = *source;
                scope.spawn(move || parse_socket_source(source))
            })
            .collect();
        handles
            .into_iter()
            .map(|handle| handle.join().unwrap_or_default())
            .collect()
    });
    parts.into_iter().flatten().collect()
}
