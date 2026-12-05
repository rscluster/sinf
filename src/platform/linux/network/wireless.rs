use std::collections::HashMap;
use std::ffi::OsString;
use std::fs;
use std::path::Path;

use crate::{NetworkData, WirelessInfo};

use super::nl80211;

const IFNAMSIZ: usize = 16;
const SIOCGIWESSID: libc::c_ulong = 0x8B1B;

#[repr(C)]
#[derive(Clone, Copy)]
struct IwPoint {
    pointer: *mut libc::c_void,
    length: u16,
    flags: u16,
}

#[repr(C)]
union IwReqData {
    essid: IwPoint,
}

#[repr(C)]
struct IwReq {
    ifr_name: [libc::c_char; IFNAMSIZ],
    u: IwReqData,
}

fn ssid(name: &str) -> Option<String> {
    if name.len() >= IFNAMSIZ {
        return None;
    }
    let mut essid = [0u8; 33];
    let mut request: IwReq = unsafe { std::mem::zeroed() };
    for (dst, src) in request.ifr_name.iter_mut().zip(name.as_bytes()) {
        *dst = *src as libc::c_char;
    }
    request.u.essid.pointer = essid.as_mut_ptr() as *mut libc::c_void;
    request.u.essid.length = (essid.len() - 1) as u16;

    let fd = unsafe { libc::socket(libc::AF_INET, libc::SOCK_DGRAM, 0) };
    if fd < 0 {
        return None;
    }
    let result = unsafe { libc::ioctl(fd, SIOCGIWESSID, &mut request) };
    unsafe {
        libc::close(fd);
    }
    if result < 0 {
        return None;
    }
    let length = unsafe { request.u.essid.length as usize }.min(essid.len());
    let value = String::from_utf8_lossy(&essid[..length]);
    let value = value.trim_matches('\0').trim();
    (!value.is_empty()).then(|| value.to_owned())
}

fn parse_wireless() -> HashMap<String, WirelessInfo> {
    let Ok(content) = fs::read_to_string("/proc/net/wireless") else {
        return HashMap::new();
    };
    let mut interfaces = HashMap::new();
    for line in content.lines().skip(2) {
        let Some((name, rest)) = line.split_once(':') else {
            continue;
        };
        let name = name.trim();
        let values = rest.split_whitespace().collect::<Vec<_>>();
        let signal_dbm = values
            .get(2)
            .and_then(|value| value.trim_end_matches('.').parse::<f32>().ok())
            .map(|value| value as i32);
        let link_quality = values
            .get(1)
            .and_then(|value| value.trim_end_matches('.').parse::<f32>().ok())
            .map(|value| value as u8);
        interfaces.insert(
            name.to_owned(),
            WirelessInfo {
                ssid: ssid(name),
                signal_dbm,
                link_quality,
                frequency_mhz: None,
            },
        );
    }
    interfaces
}

fn is_wireless(name: &str) -> bool {
    Path::new("/sys/class/net")
        .join(name)
        .join("wireless")
        .exists()
}

pub(crate) fn refresh_wireless(interfaces: &mut HashMap<OsString, NetworkData>) {
    let wireless = parse_wireless();
    let nl80211 = nl80211::interface_info();
    for (name, interface) in interfaces.iter_mut() {
        let key = name.to_string_lossy();
        if !is_wireless(key.as_ref()) {
            interface.inner.wireless = None;
            continue;
        }
        let mut info = wireless.get(key.as_ref()).cloned().unwrap_or_default();
        if let Some(nl80211) = nl80211.get(key.as_ref()) {
            info.ssid = info.ssid.or_else(|| nl80211.ssid.clone());
            info.signal_dbm = info.signal_dbm.or(nl80211.signal_dbm);
            info.frequency_mhz = info.frequency_mhz.or(nl80211.frequency_mhz);
        }
        if info.ssid.is_none() {
            info.ssid = ssid(key.as_ref());
        }
        if info.link_quality.is_none()
            && let Some(signal) = info.signal_dbm
        {
            info.link_quality = Some(((signal + 100) * 2).clamp(0, 100) as u8);
        }
        interface.inner.wireless = (info != WirelessInfo::default()).then_some(info);
    }
}
