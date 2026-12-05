use std::collections::HashMap;
use std::ffi::OsString;
use std::fs;
use std::path::Path;

use crate::sys::ffi::wireless::ssid;
use crate::{NetworkData, WirelessInfo};

use super::nl80211;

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
