use std::collections::HashMap;

use crate::ProcessNetwork;
use crate::sys::utils::{NLM_F_DUMP, NLM_F_REQUEST, Netlink, attributes};

use super::ProcessInner;

const NETLINK_SOCK_DIAG: libc::c_int = 4;
const SOCK_DIAG_BY_FAMILY: u16 = 20;
const AF_INET: u8 = 2;
const AF_INET6: u8 = 10;
const IPPROTO_TCP: u8 = 6;
const INET_DIAG_INFO: u16 = 2;

#[repr(C)]
#[derive(Clone, Copy)]
struct TcpInfo {
    tcpi_state: u8,
    tcpi_ca_state: u8,
    tcpi_retransmits: u8,
    tcpi_probes: u8,
    tcpi_backoff: u8,
    tcpi_options: u8,
    tcpi_snd_wscale: u8,
    tcpi_rcv_wscale: u8,
    tcpi_rto: u32,
    tcpi_ato: u32,
    tcpi_snd_mss: u32,
    tcpi_rcv_mss: u32,
    tcpi_unacked: u32,
    tcpi_sacked: u32,
    tcpi_lost: u32,
    tcpi_retrans: u32,
    tcpi_fackets: u32,
    tcpi_last_data_sent: u32,
    tcpi_last_ack_sent: u32,
    tcpi_last_data_recv: u32,
    tcpi_last_ack_recv: u32,
    tcpi_pmtu: u32,
    tcpi_rcv_ssthresh: u32,
    tcpi_rtt: u32,
    tcpi_rttvar: u32,
    tcpi_snd_ssthresh: u32,
    tcpi_snd_cwnd: u32,
    tcpi_advmss: u32,
    tcpi_reordering: u32,
    tcpi_rcv_rtt: u32,
    tcpi_rcv_space: u32,
    tcpi_total_retrans: u32,
    tcpi_pacing_rate: u64,
    tcpi_max_pacing_rate: u64,
    tcpi_bytes_acked: u64,
    tcpi_bytes_received: u64,
}

const _: () = assert!(std::mem::size_of::<TcpInfo>() == 136);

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
            if kind != INET_DIAG_INFO || value.len() < std::mem::size_of::<TcpInfo>() {
                continue;
            }
            // SAFETY: `TcpInfo` is plain data and the attribute is long enough.
            let info = unsafe { std::ptr::read_unaligned(value.as_ptr() as *const TcpInfo) };
            sockets.insert(inode, (info.tcpi_bytes_received, info.tcpi_bytes_acked));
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
        let mut usage = ProcessNetwork::default();
        for inode in inodes {
            if let Some((received, transmitted)) = sockets.get(&inode) {
                usage.received_bytes = usage.received_bytes.saturating_add(*received);
                usage.transmitted_bytes = usage.transmitted_bytes.saturating_add(*transmitted);
                usage.tcp_sockets += 1;
            }
        }
        Some(usage)
    }
}
