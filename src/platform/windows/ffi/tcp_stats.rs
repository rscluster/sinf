//! Per-process TCP accounting through the Windows TCP extended statistics API.

use std::ffi::c_void;
use std::mem::size_of;

use windows::Win32::Foundation::{ERROR_INSUFFICIENT_BUFFER, ERROR_SUCCESS};
use windows::Win32::NetworkManagement::IpHelper::{
    GetExtendedTcpTable, GetPerTcp6ConnectionEStats, GetPerTcpConnectionEStats, MIB_TCP_STATE,
    MIB_TCP6ROW, MIB_TCP6ROW_OWNER_PID, MIB_TCPROW_LH, MIB_TCPROW_LH_0, MIB_TCPROW_OWNER_PID,
    SetPerTcp6ConnectionEStats, SetPerTcpConnectionEStats, TCP_ESTATS_DATA_ROD_v0,
    TCP_ESTATS_DATA_RW_v0, TCP_TABLE_OWNER_PID_ALL, TcpConnectionEstatsData,
};
use windows::Win32::Networking::WinSock::{AF_INET, AF_INET6, IN6_ADDR, IN6_ADDR_0};

use crate::Pid;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct TcpStats {
    pub(crate) received_bytes: u64,
    pub(crate) transmitted_bytes: u64,
    pub(crate) tcp_sockets: usize,
}

pub(crate) fn process_tcp_stats(pid: Pid) -> Option<TcpStats> {
    let mut stats = TcpStats::default();

    for row in tcp_rows_v4() {
        if row.dwOwningPid != pid.as_u32() {
            continue;
        }
        stats.tcp_sockets += 1;
        if let Some((received, transmitted)) = connection_stats_v4(&row) {
            stats.received_bytes = stats.received_bytes.saturating_add(received);
            stats.transmitted_bytes = stats.transmitted_bytes.saturating_add(transmitted);
        }
    }

    for row in tcp_rows_v6() {
        if row.dwOwningPid != pid.as_u32() {
            continue;
        }
        stats.tcp_sockets += 1;
        if let Some((received, transmitted)) = connection_stats_v6(&row) {
            stats.received_bytes = stats.received_bytes.saturating_add(received);
            stats.transmitted_bytes = stats.transmitted_bytes.saturating_add(transmitted);
        }
    }

    (stats.tcp_sockets > 0).then_some(stats)
}

fn tcp_rows_v4() -> Vec<MIB_TCPROW_OWNER_PID> {
    let buffer = match tcp_table(AF_INET.0 as u32) {
        Some(buffer) => buffer,
        None => return Vec::new(),
    };
    let count = unsafe { *buffer.as_ptr() } as usize;
    let rows = unsafe {
        (buffer.as_ptr() as *const u8).add(size_of::<u32>()) as *const MIB_TCPROW_OWNER_PID
    };
    (0..count)
        .map(|index| unsafe { *rows.add(index) })
        .collect()
}

fn tcp_rows_v6() -> Vec<MIB_TCP6ROW_OWNER_PID> {
    let buffer = match tcp_table(AF_INET6.0 as u32) {
        Some(buffer) => buffer,
        None => return Vec::new(),
    };
    let count = unsafe { *buffer.as_ptr() } as usize;
    let rows = unsafe {
        (buffer.as_ptr() as *const u8).add(size_of::<u32>()) as *const MIB_TCP6ROW_OWNER_PID
    };
    (0..count)
        .map(|index| unsafe { *rows.add(index) })
        .collect()
}

fn tcp_table(family: u32) -> Option<Vec<u32>> {
    let mut size = 0u32;
    let first =
        unsafe { GetExtendedTcpTable(None, &mut size, false, family, TCP_TABLE_OWNER_PID_ALL, 0) };
    if first != ERROR_INSUFFICIENT_BUFFER.0 && first != ERROR_SUCCESS.0 {
        return None;
    }
    if size == 0 {
        return Some(Vec::new());
    }

    let mut buffer = vec![0u32; (size as usize).div_ceil(4)];
    let result = unsafe {
        GetExtendedTcpTable(
            Some(buffer.as_mut_ptr().cast::<c_void>()),
            &mut size,
            false,
            family,
            TCP_TABLE_OWNER_PID_ALL,
            0,
        )
    };
    (result == ERROR_SUCCESS.0).then_some(buffer)
}

fn connection_stats_v4(row: &MIB_TCPROW_OWNER_PID) -> Option<(u64, u64)> {
    let lh = MIB_TCPROW_LH {
        Anonymous: MIB_TCPROW_LH_0 {
            dwState: row.dwState,
        },
        dwLocalAddr: row.dwLocalAddr,
        dwLocalPort: row.dwLocalPort,
        dwRemoteAddr: row.dwRemoteAddr,
        dwRemotePort: row.dwRemotePort,
    };
    let rw = TCP_ESTATS_DATA_RW_v0 {
        EnableCollection: 1,
    };
    let rw_bytes = unsafe {
        std::slice::from_raw_parts(
            &rw as *const _ as *const u8,
            size_of::<TCP_ESTATS_DATA_RW_v0>(),
        )
    };
    let set_result =
        unsafe { SetPerTcpConnectionEStats(&lh, TcpConnectionEstatsData, rw_bytes, 0, 0) };
    if set_result != ERROR_SUCCESS.0 {
        sinf_debug!("SetPerTcpConnectionEStats(v4) failed: {set_result}");
        return None;
    }

    let mut rod = TCP_ESTATS_DATA_ROD_v0::default();
    let rod_bytes = unsafe {
        std::slice::from_raw_parts_mut(
            &mut rod as *mut _ as *mut u8,
            size_of::<TCP_ESTATS_DATA_ROD_v0>(),
        )
    };
    let result = unsafe {
        GetPerTcpConnectionEStats(
            &lh,
            TcpConnectionEstatsData,
            None,
            0,
            None,
            0,
            Some(rod_bytes),
            0,
        )
    };
    (result == ERROR_SUCCESS.0).then_some((rod.ThruBytesReceived, rod.ThruBytesAcked))
}

fn connection_stats_v6(row: &MIB_TCP6ROW_OWNER_PID) -> Option<(u64, u64)> {
    let lh = MIB_TCP6ROW {
        State: MIB_TCP_STATE(row.dwState as i32),
        LocalAddr: IN6_ADDR {
            u: IN6_ADDR_0 {
                Byte: row.ucLocalAddr,
            },
        },
        dwLocalScopeId: row.dwLocalScopeId,
        dwLocalPort: row.dwLocalPort,
        RemoteAddr: IN6_ADDR {
            u: IN6_ADDR_0 {
                Byte: row.ucRemoteAddr,
            },
        },
        dwRemoteScopeId: row.dwRemoteScopeId,
        dwRemotePort: row.dwRemotePort,
    };
    let rw = TCP_ESTATS_DATA_RW_v0 {
        EnableCollection: 1,
    };
    let rw_bytes = unsafe {
        std::slice::from_raw_parts(
            &rw as *const _ as *const u8,
            size_of::<TCP_ESTATS_DATA_RW_v0>(),
        )
    };
    let set_result =
        unsafe { SetPerTcp6ConnectionEStats(&lh, TcpConnectionEstatsData, rw_bytes, 0, 0) };
    if set_result != ERROR_SUCCESS.0 {
        sinf_debug!("SetPerTcp6ConnectionEStats failed: {set_result}");
        return None;
    }

    let mut rod = TCP_ESTATS_DATA_ROD_v0::default();
    let rod_bytes = unsafe {
        std::slice::from_raw_parts_mut(
            &mut rod as *mut _ as *mut u8,
            size_of::<TCP_ESTATS_DATA_ROD_v0>(),
        )
    };
    let result = unsafe {
        GetPerTcp6ConnectionEStats(
            &lh,
            TcpConnectionEstatsData,
            None,
            0,
            None,
            0,
            Some(rod_bytes),
            0,
        )
    };
    (result == ERROR_SUCCESS.0).then_some((rod.ThruBytesReceived, rod.ThruBytesAcked))
}
