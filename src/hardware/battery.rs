/// Kind of a power supply.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PowerSupplyKind {
    /// Rechargeable battery (`Battery`).
    Battery,
    /// Uninterruptible power supply (`UPS`).
    Ups,
    /// Mains/AC adapter (`Mains`).
    Mains,
    /// USB power source (`USB`, `USB_DCP`, `USB_CDP`, ...).
    Usb,
    /// Wireless power source (`Wireless`).
    Wireless,
    /// Unknown power source (`Unknown`, or missing type).
    Unknown,
    /// Any other kernel-reported type.
    Other(String),
}

impl PowerSupplyKind {
    /// Maps a raw sysfs `type` value to a power supply kind.
    #[cfg(any(target_os = "linux", target_os = "android"))]
    pub(crate) fn parse(raw: Option<&str>) -> Self {
        let Some(raw) = raw.map(str::trim).filter(|value| !value.is_empty()) else {
            return Self::Unknown;
        };
        match raw {
            "Battery" => Self::Battery,
            "UPS" => Self::Ups,
            "Mains" => Self::Mains,
            "Wireless" => Self::Wireless,
            "Unknown" => Self::Unknown,
            value
                if value.eq_ignore_ascii_case("usb")
                    || value.to_ascii_uppercase().starts_with("USB_") =>
            {
                Self::Usb
            }
            value => Self::Other(value.to_string()),
        }
    }
}

/// A battery or power supply.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, PartialEq)]
pub struct Battery {
    /// Kernel name.
    pub name: String,
    /// Charging status.
    pub status: Option<String>,
    /// Charge percentage.
    pub capacity: Option<f32>,
    /// Current energy in µWh.
    pub energy_now: Option<u64>,
    /// Full energy in µWh.
    pub energy_full: Option<u64>,
    /// Current power draw in µW.
    pub power_draw: Option<u64>,
    /// Voltage in µV.
    pub voltage: Option<u64>,
    /// Charge cycles.
    pub cycle_count: Option<u32>,
    /// Health string.
    pub health: Option<String>,
    /// Manufacturer.
    pub manufacturer: Option<String>,
    /// Model name.
    pub model: Option<String>,
    /// Serial number.
    pub serial: Option<String>,
    /// Battery technology.
    pub technology: Option<String>,
}

/// A power supply entry.
///
/// On Linux and Android this comes from `/sys/class/power_supply` and follows
/// the kernel ABI: energy is stored in µWh, charge in µAh, power in µW, voltage
/// in µV, current in µA and temperature is converted from tenths of a degree
/// Celsius into °C. On macOS IOKit.ps sources are mapped to the same fields and
/// units when exposed, with `capacity` reported as a percentage.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, PartialEq)]
pub struct PowerSupply {
    /// Kernel name.
    pub name: String,
    /// Power supply kind.
    pub kind: PowerSupplyKind,
    /// Charging status (`Charging`, `Discharging`, ...).
    pub status: Option<String>,
    /// Whether the supply is online (AC/USB plugged in).
    pub online: Option<bool>,
    /// Whether the supply/battery is present.
    pub present: Option<bool>,
    /// Charge percentage (0-100).
    pub capacity: Option<f32>,
    /// Coarse capacity level (`Unknown`, `Critical`, `Low`, ...).
    pub capacity_level: Option<String>,
    /// Current energy in µWh.
    pub energy_now: Option<u64>,
    /// Full energy in µWh.
    pub energy_full: Option<u64>,
    /// Design energy in µWh.
    pub energy_design: Option<u64>,
    /// Current charge in µAh.
    pub charge_now: Option<u64>,
    /// Full charge in µAh.
    pub charge_full: Option<u64>,
    /// Design charge in µAh.
    pub charge_design: Option<u64>,
    /// Current power draw in µW.
    pub power_draw: Option<u64>,
    /// Voltage in µV.
    pub voltage: Option<u64>,
    /// Current in µA.
    pub current: Option<u64>,
    /// Remaining time to empty in seconds.
    pub time_to_empty_seconds: Option<u64>,
    /// Remaining time to full in seconds.
    pub time_to_full_seconds: Option<u64>,
    /// Charge cycles.
    pub cycle_count: Option<u32>,
    /// Health string.
    pub health: Option<String>,
    /// Manufacturer.
    pub manufacturer: Option<String>,
    /// Model name.
    pub model: Option<String>,
    /// Serial number.
    pub serial: Option<String>,
    /// Battery technology.
    pub technology: Option<String>,
    /// Supply scope (`System`, `Device`, ...).
    pub scope: Option<String>,
    /// Temperature in °C (sysfs `temp` is reported in tenths of a degree).
    pub temperature_celsius: Option<f32>,
}
