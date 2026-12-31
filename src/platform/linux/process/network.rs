use std::collections::HashMap;

use crate::sys::ffi::netlink::{NLM_F_DUMP, NLM_F_REQUEST, Netlink, attributes};
use crate::{Pid, Process, ProcessNetwork};

use super::ProcessInner;

const NETLINK_SOCK_DIAG: libc::c_int = 4;
const SOCK_DIAG_BY_FAMILY: u16 = 20;
const AF_INET: u8 = 2;
const AF_INET6: u8 = 10;
const IPPROTO_TCP: u8 = 6;
const INET_DIAG_INFO: u16 = 2;

fn request(family: u8) -> Vec<u8> {
    let mut payload = Vec::with_capacity(56);
    payload.push(family);
    payload.push(IPPROTO_TCP);
    payload.push(INET_DIAG_INFO as u8);
    payload.push(0);
    payload.extend_from_slice(&u32::MAX.to_ne_bytes());
    payload.extend_from_slice(&[0u8; 48]);
    payload
}

fn tcp_sockets(netlink: &mut Netlink, family: u8) -> Option<HashMap<u64, (u64, u64)>> {
    let messages = netlink.request(
        SOCK_DIAG_BY_FAMILY,
        NLM_F_REQUEST | NLM_F_DUMP,
        &request(family),
    )?;
    let mut sockets = HashMap::new();
    for message in messages {
        if message.len() < 72 {
            continue;
        }
        let inode = u32::from_ne_bytes([message[68], message[69], message[70], message[71]]) as u64;
        if inode == 0 {
            continue;
        }
        for (kind, value) in attributes(&message[72..]) {
            if kind != INET_DIAG_INFO || value.len() < 136 {
                continue;
            }
            // TCP_INFO layout: tcpi_bytes_acked at 120, tcpi_bytes_received at 128.
            let Some(transmitted) = value
                .get(120..128)
                .and_then(|value| value.try_into().ok())
                .map(u64::from_ne_bytes)
            else {
                continue;
            };
            let Some(received) = value
                .get(128..136)
                .and_then(|value| value.try_into().ok())
                .map(u64::from_ne_bytes)
            else {
                continue;
            };
            sockets.insert(inode, (received, transmitted));
            break;
        }
    }
    Some(sockets)
}

impl ProcessInner {
    pub(crate) fn network_usage(&self) -> Option<ProcessNetwork> {
        let inodes = self.socket_inodes()?;
        if inodes.is_empty() {
            return Some(ProcessNetwork::default());
        }
        let mut netlink = Netlink::open(NETLINK_SOCK_DIAG)?;
        let mut sockets = tcp_sockets(&mut netlink, AF_INET)?;
        if let Some(sockets6) = tcp_sockets(&mut netlink, AF_INET6) {
            sockets.extend(sockets6);
        }
        Some(usage_from_sockets(&inodes, &sockets))
    }
}

fn usage_from_sockets(inodes: &[u64], sockets: &HashMap<u64, (u64, u64)>) -> ProcessNetwork {
    let mut usage = ProcessNetwork::default();
    for inode in inodes {
        if let Some((received, transmitted)) = sockets.get(inode) {
            usage.received_bytes = usage.received_bytes.saturating_add(*received);
            usage.transmitted_bytes = usage.transmitted_bytes.saturating_add(*transmitted);
            usage.tcp_sockets += 1;
        }
    }
    usage
}

/// Batch form of `Process::network_usage`: dumps the TCP socket table once
/// for all requested processes.
pub(crate) fn network_usages(
    processes: &HashMap<Pid, Process>,
    pids: &[Pid],
) -> HashMap<Pid, ProcessNetwork> {
    let mut result = HashMap::new();
    let mut pending: Vec<(Pid, Vec<u64>)> = Vec::new();
    for &pid in pids {
        let Some(process) = processes.get(&pid) else {
            continue;
        };
        let Some(inodes) = process.inner.socket_inodes() else {
            continue;
        };
        if inodes.is_empty() {
            result.insert(pid, ProcessNetwork::default());
        } else {
            pending.push((pid, inodes));
        }
    }
    if pending.is_empty() {
        return result;
    }
    let Some(mut netlink) = Netlink::open(NETLINK_SOCK_DIAG) else {
        return result;
    };
    let Some(mut sockets) = tcp_sockets(&mut netlink, AF_INET) else {
        return result;
    };
    if let Some(sockets6) = tcp_sockets(&mut netlink, AF_INET6) {
        sockets.extend(sockets6);
    }
    for (pid, inodes) in pending {
        result.insert(pid, usage_from_sockets(&inodes, &sockets));
    }
    result
}
