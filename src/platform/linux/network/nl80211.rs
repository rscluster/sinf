use std::collections::HashMap;
use std::path::Path;
use std::sync::OnceLock;

use crate::WirelessInfo;
use crate::sys::ffi::netlink::{
    NLM_F_DUMP, NLM_F_REQUEST, Netlink, attribute, attributes, push_u16,
};

const NETLINK_GENERIC: libc::c_int = 16;
const GENL_ID_CTRL: u16 = 0x10;
const CTRL_CMD_GETFAMILY: u8 = 3;
const CTRL_ATTR_FAMILY_ID: u16 = 1;
const CTRL_ATTR_FAMILY_NAME: u16 = 2;

const NL80211_CMD_GET_INTERFACE: u8 = 5;
const NL80211_CMD_GET_STATION: u8 = 17;
const NL80211_ATTR_IFINDEX: u16 = 3;
const NL80211_ATTR_IFNAME: u16 = 4;
const NL80211_ATTR_WIPHY_FREQ: u16 = 38;
const NL80211_ATTR_SSID: u16 = 52;
const NL80211_ATTR_STA_INFO: u16 = 21;
const NL80211_STA_INFO_SIGNAL: u16 = 7;
const NL80211_STA_INFO_SIGNAL_AVG: u16 = 45;

fn value_u32(data: &[u8]) -> Option<u32> {
    (data.len() >= 4).then(|| u32::from_ne_bytes([data[0], data[1], data[2], data[3]]))
}

fn value_string(data: &[u8]) -> Option<String> {
    let end = data
        .iter()
        .position(|value| *value == 0)
        .unwrap_or(data.len());
    let value = String::from_utf8_lossy(&data[..end]).trim().to_owned();
    (!value.is_empty()).then_some(value)
}

fn payload(command: u8, attributes: &[u8]) -> Vec<u8> {
    let mut payload = Vec::with_capacity(4 + attributes.len());
    payload.push(command);
    payload.push(0);
    push_u16(&mut payload, 0);
    payload.extend_from_slice(attributes);
    payload
}

fn resolve_family_id() -> Option<u16> {
    let mut netlink = Netlink::open(NETLINK_GENERIC)?;
    let mut name = b"nl80211".to_vec();
    name.push(0);
    let messages = netlink.request(
        GENL_ID_CTRL,
        NLM_F_REQUEST,
        &payload(CTRL_CMD_GETFAMILY, &attribute(CTRL_ATTR_FAMILY_NAME, &name)),
    )?;
    for message in messages {
        for (kind, value) in attributes(message.get(4..)?) {
            if kind == CTRL_ATTR_FAMILY_ID && value.len() >= 2 {
                return Some(u16::from_ne_bytes([value[0], value[1]]));
            }
        }
    }
    None
}

fn family_id() -> Option<u16> {
    static FAMILY: OnceLock<Option<u16>> = OnceLock::new();
    *FAMILY.get_or_init(resolve_family_id)
}

fn interfaces(netlink: &mut Netlink, family: u16) -> HashMap<u32, (String, WirelessInfo)> {
    let Some(messages) = netlink.request(
        family,
        NLM_F_REQUEST | NLM_F_DUMP,
        &payload(NL80211_CMD_GET_INTERFACE, &[]),
    ) else {
        return HashMap::new();
    };
    let mut output = HashMap::new();
    for message in messages {
        let Some(data) = message.get(4..) else {
            continue;
        };
        let mut index = None;
        let mut name = None;
        let mut info = WirelessInfo::default();
        for (kind, value) in attributes(data) {
            match kind {
                NL80211_ATTR_IFINDEX => index = value_u32(value),
                NL80211_ATTR_IFNAME => name = value_string(value),
                NL80211_ATTR_SSID => info.ssid = value_string(value),
                NL80211_ATTR_WIPHY_FREQ => info.frequency_mhz = value_u32(value),
                _ => {}
            }
        }
        if let (Some(index), Some(name)) = (index, name) {
            output.insert(index, (name, info));
        }
    }
    output
}

fn signals(
    netlink: &mut Netlink,
    family: u16,
    interfaces: &mut HashMap<u32, (String, WirelessInfo)>,
) {
    for (index, (_, interface)) in interfaces.iter_mut() {
        if interface.ssid.is_none() && interface.frequency_mhz.is_none() {
            continue;
        }
        let Some(messages) = netlink.request(
            family,
            NLM_F_REQUEST | NLM_F_DUMP,
            &payload(
                NL80211_CMD_GET_STATION,
                &attribute(NL80211_ATTR_IFINDEX, &index.to_ne_bytes()),
            ),
        ) else {
            continue;
        };
        for message in messages {
            let Some(data) = message.get(4..) else {
                continue;
            };
            let mut signal = None;
            for (kind, value) in attributes(data) {
                if kind == NL80211_ATTR_STA_INFO {
                    for (kind, value) in attributes(value) {
                        if matches!(kind, NL80211_STA_INFO_SIGNAL | NL80211_STA_INFO_SIGNAL_AVG)
                            && !value.is_empty()
                        {
                            signal = Some(value[0] as i8 as i32);
                        }
                    }
                }
            }
            if signal.is_some() {
                interface.signal_dbm = signal;
                break;
            }
        }
    }
}

pub(super) fn interface_info() -> HashMap<String, WirelessInfo> {
    if !Path::new("/sys/class/ieee80211").exists() {
        return HashMap::new();
    }
    let Some(family) = family_id() else {
        return HashMap::new();
    };
    let Some(mut netlink) = Netlink::open(NETLINK_GENERIC) else {
        return HashMap::new();
    };
    let mut by_index = interfaces(&mut netlink, family);
    signals(&mut netlink, family, &mut by_index);
    by_index
        .into_iter()
        .map(|(_, (name, info))| (name, info))
        .collect()
}
