# Hardware inventory

```rust,no_run
# fn main() -> Result<(), Box<dyn std::error::Error>> {
use sinf::hardware::Hardware;

let hardware = Hardware::new()?;

if let Some(bios) = &hardware.bios {
    println!("BIOS: {:?} {:?}", bios.vendor, bios.version);
}
for module in &hardware.memory_devices {
    println!(
        "RAM: {:?} populated={} {:?}",
        module.locator, module.is_populated, module.size_bytes
    );
}
for device in &hardware.pci_devices {
    println!(
        "PCI {} {:04x}:{:04x} link={:?}x{:?}",
        device.address, device.vendor_id, device.device_id,
        device.current_link_speed_gtps, device.current_link_width
    );
}
for device in &hardware.usb_devices {
    println!("USB {:04x}:{:04x}", device.vendor_id, device.product_id);
}
for device in &hardware.network_devices {
    println!(
        "NET {} {:?} wireless={} usb={:?}",
        device.name, device.bus_type, device.is_wireless, device.usb
    );
}
for supply in &hardware.power_supplies {
    println!(
        "POWER {:?} {} online={:?} capacity={:?}",
        supply.kind, supply.name, supply.online, supply.capacity
    );
}
for sensor in &hardware.sensors {
    println!(
        "{:?} {} = {} min={:?} max={:?} alarm={:?}",
        sensor.kind, sensor.label, sensor.value, sensor.min, sensor.max, sensor.alarm
    );
}
# Ok(())
# }
```

`Hardware::new()` loads a snapshot. `hardware.refresh()` reloads it. Some
fields are empty when the platform, permissions or drivers do not expose them.

`Hardware::new_with_specifics(HardwareRefreshKind)` loads only the selected
sections; build the kind from `HardwareRefreshKind::nothing()` or `everything()`
with `with_firmware()`, `with_memory_devices()`, `with_network_devices()`,
`with_pci_devices()`, `with_usb_devices()`, `with_power_supplies()`,
`with_sensors()`, `with_displays()` and `with_storage_devices()`. Linux,
Android and macOS run only those loaders; other platforms keep the full
`Hardware::new()` behavior.
