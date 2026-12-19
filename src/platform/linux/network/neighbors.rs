use std::collections::HashMap;
use std::fs;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::path::Path;
use std::str::FromStr;

use crate::sys::ffi::netlink::{NLM_F_DUMP, NLM_F_REQUEST, Netlink, attributes};
use crate::{MacAddr, Neighbor, NeighborState};

// rtnetlink message types and neighbour attributes from `<linux/neighbour.h>`.
const RTM_GETNEIGH: u16 = 30;
const NDA_DST: u16 = 1;
const NDA_LLADDR: u16 = 2;
const NTF_ROUTER: u8 = 0x80;

fn ndmsg_payload(family: u8) -> [u8; 12] {
    let mut payload = [0u8; 12];
    payload[0] = family;
    payload
}

fn ip_from_bytes(family: u8, data: &[u8]) -> Option<IpAddr> {
    match (family as libc::c_int, data.len()) {
        (libc::AF_INET, 4) => {
            let octets: [u8; 4] = data.try_into().ok()?;
            Some(IpAddr::V4(Ipv4Addr::from(octets)))
        }
        (libc::AF_INET6, 16) => {
            let octets: [u8; 16] = data.try_into().ok()?;
            Some(IpAddr::V6(Ipv6Addr::from(octets)))
        }
        _ => None,
    }
}

fn mac_from_bytes(data: &[u8]) -> Option<MacAddr> {
    if data.len() < 6 {
        return None;
    }
    let mut bytes = [0u8; 6];
    bytes.copy_from_slice(&data[..6]);
    let mac = MacAddr(bytes);
    (!mac.is_unspecified()).then_some(mac)
}

fn parse_neighbor_message(
    message: &[u8],
    interface_names: &HashMap<u32, String>,
) -> Option<Neighbor> {
    if message.len() < 12 {
        return None;
    }

    let family = message[0];
    let ifindex = i32::from_ne_bytes(message[4..8].try_into().ok()?);
    let state_raw = u16::from_ne_bytes(message[8..10].try_into().ok()?);
    let flags = message[10];

    let mut ip = None;
    let mut mac_address = None;
    for (kind, value) in attributes(&message[12..]) {
        match kind {
            NDA_DST => ip = ip_from_bytes(family, value),
            NDA_LLADDR => mac_address = mac_from_bytes(value),
            _ => {}
        }
    }

    Some(Neighbor {
        ip: ip?,
        mac_address,
        interface: u32::try_from(ifindex)
            .ok()
            .and_then(|index| interface_names.get(&index).cloned()),
        state: NeighborState::from_raw(state_raw),
        is_router: flags & NTF_ROUTER != 0,
    })
}

fn netlink_neighbors(interface_names: &HashMap<u32, String>) -> Vec<Neighbor> {
    let Some(mut netlink) = Netlink::open(libc::NETLINK_ROUTE) else {
        return Vec::new();
    };

    let mut output = Vec::new();
    for family in [libc::AF_INET, libc::AF_INET6] {
        let payload = ndmsg_payload(family as u8);
        let Some(messages) = netlink.request(RTM_GETNEIGH, NLM_F_REQUEST | NLM_F_DUMP, &payload)
        else {
            continue;
        };
        for message in messages {
            if let Some(neighbor) = parse_neighbor_message(&message, interface_names) {
                output.push(neighbor);
            }
        }
    }
    output
}

fn interface_names(sysfs_net: &Path) -> HashMap<u32, String> {
    let Ok(entries) = fs::read_dir(sysfs_net) else {
        return HashMap::new();
    };

    let mut names = HashMap::new();
    for entry in entries.flatten() {
        let Ok(content) = fs::read_to_string(entry.path().join("ifindex")) else {
            continue;
        };
        let Ok(index) = content.trim().parse::<u32>() else {
            continue;
        };
        names.insert(index, entry.file_name().to_string_lossy().into_owned());
    }
    names
}

fn parse_hex_flags(value: &str) -> Option<u32> {
    let value = value
        .strip_prefix("0x")
        .or_else(|| value.strip_prefix("0X"))
        .unwrap_or(value);
    u32::from_str_radix(value, 16).ok()
}

fn parse_proc_net_arp(content: &str) -> Vec<Neighbor> {
    content
        .lines()
        .skip(1)
        .filter_map(|line| {
            let fields = line.split_whitespace().collect::<Vec<_>>();
            if fields.len() < 6 {
                return None;
            }
            let ip = fields[0].parse::<IpAddr>().ok()?;
            let flags = parse_hex_flags(fields[2])?;
            let mac_address = MacAddr::from_str(fields[3])
                .ok()
                .filter(|mac| !mac.is_unspecified());
            let state = if flags & 0x4 != 0 {
                NeighborState::Permanent
            } else if flags & 0x2 != 0 {
                NeighborState::Reachable
            } else {
                NeighborState::Incomplete
            };
            Some(Neighbor {
                ip,
                mac_address,
                interface: Some(fields[5].to_owned()),
                state,
                is_router: false,
            })
        })
        .collect()
}

/// Returns the kernel neighbour (ARP/NDP) table on Linux and Android.
///
/// Uses netlink `RTM_GETNEIGH` and falls back to `/proc/net/arp` for IPv4
/// when netlink fails or returns no entries.
pub(crate) fn neighbors() -> Vec<Neighbor> {
    let interface_names = interface_names(Path::new("/sys/class/net"));
    let neighbors = netlink_neighbors(&interface_names);
    if !neighbors.is_empty() {
        return neighbors;
    }
    fs::read_to_string("/proc/net/arp")
        .map(|content| parse_proc_net_arp(&content))
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sys::ffi::netlink::attribute;

    fn neighbor_message(
        family: libc::c_int,
        ifindex: i32,
        state: u16,
        flags: u8,
        attributes: &[u8],
    ) -> Vec<u8> {
        let mut message = ndmsg_payload(family as u8).to_vec();
        message[4..8].copy_from_slice(&ifindex.to_ne_bytes());
        message[8..10].copy_from_slice(&state.to_ne_bytes());
        message[10] = flags;
        message.extend_from_slice(attributes);
        message
    }

    #[test]
    fn parse_neighbor_state_values() {
        assert_eq!(NeighborState::from_raw(0x01), NeighborState::Incomplete);
        assert_eq!(NeighborState::from_raw(0x02), NeighborState::Reachable);
        assert_eq!(NeighborState::from_raw(0x04), NeighborState::Stale);
        assert_eq!(NeighborState::from_raw(0x08), NeighborState::Delay);
        assert_eq!(NeighborState::from_raw(0x10), NeighborState::Probe);
        assert_eq!(NeighborState::from_raw(0x20), NeighborState::Failed);
        assert_eq!(NeighborState::from_raw(0x40), NeighborState::NoArp);
        assert_eq!(NeighborState::from_raw(0x80), NeighborState::Permanent);
        assert_eq!(NeighborState::from_raw(0x03), NeighborState::Other(3));
    }

    #[test]
    fn parse_ipv4_neighbor_message() {
        let mut attrs = attribute(NDA_DST, &[192, 168, 1, 10]);
        attrs.extend(attribute(NDA_LLADDR, &[0x02, 0, 0, 0, 0, 1]));
        let message = neighbor_message(libc::AF_INET, 2, 0x02, NTF_ROUTER, &attrs);
        let names = HashMap::from([(2u32, "eth0".to_owned())]);

        let neighbor = parse_neighbor_message(&message, &names).expect("missing neighbor");
        assert_eq!(neighbor.ip, IpAddr::V4(Ipv4Addr::new(192, 168, 1, 10)));
        assert_eq!(neighbor.mac_address, Some(MacAddr([0x02, 0, 0, 0, 0, 1])));
        assert_eq!(neighbor.interface.as_deref(), Some("eth0"));
        assert_eq!(neighbor.state, NeighborState::Reachable);
        assert!(neighbor.is_router);
    }

    #[test]
    fn parse_ipv6_neighbor_message_with_zero_mac() {
        let mut address = [0u8; 16];
        address[0] = 0xfe;
        address[1] = 0x80;
        address[15] = 0x01;
        let mut attrs = attribute(NDA_DST, &address);
        attrs.extend(attribute(NDA_LLADDR, &[0u8; 6]));
        let message = neighbor_message(libc::AF_INET6, 7, 0x04, 0, &attrs);
        let names = HashMap::new();

        let neighbor = parse_neighbor_message(&message, &names).expect("missing neighbor");
        assert_eq!(
            neighbor.ip,
            IpAddr::V6(Ipv6Addr::new(0xfe80, 0, 0, 0, 0, 0, 0, 1))
        );
        assert_eq!(neighbor.mac_address, None);
        assert_eq!(neighbor.interface, None);
        assert_eq!(neighbor.state, NeighborState::Stale);
        assert!(!neighbor.is_router);
    }

    #[test]
    fn parse_neighbor_message_requires_destination() {
        let message = neighbor_message(
            libc::AF_INET,
            2,
            0x01,
            0,
            &attribute(NDA_LLADDR, &[0x02, 0, 0, 0, 0, 1]),
        );
        assert_eq!(parse_neighbor_message(&message, &HashMap::new()), None);
    }

    #[test]
    fn parse_proc_net_arp_fixture() {
        let fixture = "\
IP address       HW type     Flags       HW address            Mask     Device
192.168.1.1      0x1         0x2         aa:bb:cc:dd:ee:ff     *        eth0
192.168.1.2      0x1         0x4         00:00:00:00:00:00     *        eth1
192.168.1.3      0x1         0x0         00:11:22:33:44:55     *        wlan0
not a valid line
";
        let neighbors = parse_proc_net_arp(fixture);
        assert_eq!(neighbors.len(), 3);

        assert_eq!(neighbors[0].ip, IpAddr::V4(Ipv4Addr::new(192, 168, 1, 1)));
        assert_eq!(
            neighbors[0].mac_address,
            Some(MacAddr([0xaa, 0xbb, 0xcc, 0xdd, 0xee, 0xff]))
        );
        assert_eq!(neighbors[0].interface.as_deref(), Some("eth0"));
        assert_eq!(neighbors[0].state, NeighborState::Reachable);
        assert!(!neighbors[0].is_router);

        assert_eq!(neighbors[1].mac_address, None);
        assert_eq!(neighbors[1].interface.as_deref(), Some("eth1"));
        assert_eq!(neighbors[1].state, NeighborState::Permanent);

        assert_eq!(
            neighbors[2].mac_address,
            Some(MacAddr([0x00, 0x11, 0x22, 0x33, 0x44, 0x55]))
        );
        assert_eq!(neighbors[2].state, NeighborState::Incomplete);
    }

    #[test]
    fn interface_names_fixture() {
        let dir = tempfile::tempdir().expect("failed to create temporary directory");
        for (name, index) in [("eth0", "2"), ("wlan0", "3")] {
            let path = dir.path().join(name);
            fs::create_dir(&path).expect("failed to create interface directory");
            fs::write(path.join("ifindex"), format!("{index}\n")).expect("failed to write ifindex");
        }

        let names = interface_names(dir.path());
        assert_eq!(names.get(&2).map(String::as_str), Some("eth0"));
        assert_eq!(names.get(&3).map(String::as_str), Some("wlan0"));
        assert_eq!(names.get(&4), None);
    }
}
