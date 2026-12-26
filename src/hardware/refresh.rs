use crate::support::impl_get_set::impl_get_set;

/// Selects which [`Hardware`][crate::hardware::Hardware] sections to load.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HardwareRefreshKind {
    firmware: bool,
    memory_devices: bool,
    network_devices: bool,
    pci_devices: bool,
    usb_devices: bool,
    power_supplies: bool,
    sensors: bool,
    displays: bool,
    storage_devices: bool,
}

impl Default for HardwareRefreshKind {
    /// Creates a kind with every section enabled.
    fn default() -> Self {
        Self::everything()
    }
}

impl HardwareRefreshKind {
    /// Creates a kind with every section disabled.
    pub fn nothing() -> Self {
        Self {
            firmware: false,
            memory_devices: false,
            network_devices: false,
            pci_devices: false,
            usb_devices: false,
            power_supplies: false,
            sensors: false,
            displays: false,
            storage_devices: false,
        }
    }

    /// Creates a kind with every section enabled.
    pub fn everything() -> Self {
        Self {
            firmware: true,
            memory_devices: true,
            network_devices: true,
            pci_devices: true,
            usb_devices: true,
            power_supplies: true,
            sensors: true,
            displays: true,
            storage_devices: true,
        }
    }

    impl_get_set!(
        HardwareRefreshKind,
        firmware,
        with_firmware,
        without_firmware
    );
    impl_get_set!(
        HardwareRefreshKind,
        memory_devices,
        with_memory_devices,
        without_memory_devices
    );
    impl_get_set!(
        HardwareRefreshKind,
        network_devices,
        with_network_devices,
        without_network_devices
    );
    impl_get_set!(
        HardwareRefreshKind,
        pci_devices,
        with_pci_devices,
        without_pci_devices
    );
    impl_get_set!(
        HardwareRefreshKind,
        usb_devices,
        with_usb_devices,
        without_usb_devices
    );
    impl_get_set!(
        HardwareRefreshKind,
        power_supplies,
        with_power_supplies,
        without_power_supplies
    );
    impl_get_set!(HardwareRefreshKind, sensors, with_sensors, without_sensors);
    impl_get_set!(
        HardwareRefreshKind,
        displays,
        with_displays,
        without_displays
    );
    impl_get_set!(
        HardwareRefreshKind,
        storage_devices,
        with_storage_devices,
        without_storage_devices
    );
}
