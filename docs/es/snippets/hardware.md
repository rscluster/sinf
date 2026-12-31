# Inventario hardware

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

`Hardware::new()` carga un snapshot. `hardware.refresh()` lo recarga. Algunos
campos quedan vacíos cuando la plataforma, los permisos o los drivers no los
exponen.

`Hardware::new_with_specifics(HardwareRefreshKind)` carga solo las secciones
seleccionadas; construye el kind desde `HardwareRefreshKind::nothing()` o
`everything()` con `with_firmware()`, `with_memory_devices()`,
`with_network_devices()`, `with_pci_devices()`, `with_usb_devices()`,
`with_power_supplies()`, `with_sensors()`, `with_displays()` y
`with_storage_devices()`. Linux, Android y macOS ejecutan solo esos loaders;
otras plataformas mantienen el comportamiento completo de `Hardware::new()`.
