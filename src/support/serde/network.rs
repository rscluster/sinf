use std::fmt;
use std::str::FromStr;

use serde::de::{self, Visitor};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

impl Serialize for crate::Networks {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.collect_map(
            self.iter()
                .map(|(name, data)| (name.to_string_lossy(), data)),
        )
    }
}

impl Serialize for crate::NetworkData {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serialize_struct!(
            serializer,
            "NetworkData",
            28,
            "received" => self.received(),
            "total_received" => self.total_received(),
            "transmitted" => self.transmitted(),
            "total_transmitted" => self.total_transmitted(),
            "packets_received" => self.packets_received(),
            "total_packets_received" => self.total_packets_received(),
            "packets_transmitted" => self.packets_transmitted(),
            "total_packets_transmitted" => self.total_packets_transmitted(),
            "errors_on_received" => self.errors_on_received(),
            "total_errors_on_received" => self.total_errors_on_received(),
            "errors_on_transmitted" => self.errors_on_transmitted(),
            "total_errors_on_transmitted" => self.total_errors_on_transmitted(),
            "mac_address" => self.mac_address(),
            "ip_networks" => self.ip_networks(),
            "mtu" => self.mtu(),
            "transmit_link_speed" => self.transmit_link_speed(),
            "receive_link_speed" => self.receive_link_speed(),
            "operational_state" => self.operational_state(),
            "duplex" => self.duplex(),
            "carrier" => self.carrier(),
            "carrier_changes" => self.carrier_changes(),
            "rx_dropped" => self.rx_dropped(),
            "tx_dropped" => self.tx_dropped(),
            "rx_multicast" => self.rx_multicast(),
            "tx_multicast" => self.tx_multicast(),
            "collisions" => self.collisions(),
            "rx_fifo_errors" => self.rx_fifo_errors(),
            "tx_fifo_errors" => self.tx_fifo_errors(),
        )
    }
}

impl Serialize for crate::MacAddr {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_newtype_struct("MacAddr", &self.to_string())
    }
}

impl<'de> Deserialize<'de> for crate::MacAddr {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        struct MacAddrVisitor;

        impl<'de> Visitor<'de> for MacAddrVisitor {
            type Value = crate::MacAddr;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a MAC address string like `12:34:56:78:9a:bc`")
            }

            fn visit_str<E: de::Error>(self, value: &str) -> Result<Self::Value, E> {
                value.parse().map_err(E::custom)
            }

            // `Serialize` writes a newtype struct wrapping the string, so formats that preserve the wrapper (unlike JSON) call this.
            fn visit_newtype_struct<D>(self, deserializer: D) -> Result<Self::Value, D::Error>
            where
                D: Deserializer<'de>,
            {
                deserializer.deserialize_str(self)
            }
        }

        deserializer.deserialize_newtype_struct("MacAddr", MacAddrVisitor)
    }
}

impl<'de> Deserialize<'de> for crate::IpNetwork {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        #[derive(Deserialize)]
        struct Repr {
            addr: std::net::IpAddr,
            prefix: u8,
        }
        let repr = Repr::deserialize(deserializer)?;
        crate::IpNetwork::from_str(&format!("{}/{}", repr.addr, repr.prefix))
            .map_err(de::Error::custom)
    }
}

impl Serialize for crate::IpNetwork {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serialize_struct!(
            serializer,
            "IpNetwork",
            2,
            "addr" => self.addr,
            "prefix" => self.prefix,
        )
    }
}

impl Serialize for crate::InterfaceOperationalState {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_str(&self.to_string())
    }
}

impl<'de> Deserialize<'de> for crate::InterfaceOperationalState {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        struct StateVisitor;

        impl<'de> Visitor<'de> for StateVisitor {
            type Value = crate::InterfaceOperationalState;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("an interface operational state such as `up` or `down`")
            }

            fn visit_str<E: de::Error>(self, value: &str) -> Result<Self::Value, E> {
                match value.to_ascii_lowercase().as_str() {
                    "up" => Ok(crate::InterfaceOperationalState::Up),
                    "down" => Ok(crate::InterfaceOperationalState::Down),
                    "testing" => Ok(crate::InterfaceOperationalState::Testing),
                    "unknown" => Ok(crate::InterfaceOperationalState::Unknown),
                    "dormant" => Ok(crate::InterfaceOperationalState::Dormant),
                    "notpresent" => Ok(crate::InterfaceOperationalState::NotPresent),
                    "lowerlayerdown" => Ok(crate::InterfaceOperationalState::LowerLayerDown),
                    "other" => Ok(crate::InterfaceOperationalState::Other),
                    _ => Err(E::custom(format!(
                        "unknown interface operational state `{value}`"
                    ))),
                }
            }
        }

        deserializer.deserialize_str(StateVisitor)
    }
}
