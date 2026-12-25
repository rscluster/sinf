# Lectura de información de discos

```rust,no_run
# fn main() -> Result<(), Box<dyn std::error::Error>> {
use sinf::disk::Disks;

let disks = Disks::new_with_refreshed_list()?;
for disk in &disks {
    println!(
        "{:?} {:?}: {} / {} bytes",
        disk.name(),
        disk.file_system(),
        disk.available_space(),
        disk.total_space(),
    );
}
# Ok(())
# }
```

Para contadores de lectura/escritura, conserva la instancia `Disks` y
refréscala periódicamente:

```rust,no_run
# fn main() -> Result<(), Box<dyn std::error::Error>> {
use sinf::disk::Disks;

let mut disks = Disks::new_with_refreshed_list()?;
loop {
    std::thread::sleep(std::time::Duration::from_secs(1));
    disks.refresh(true);
    for disk in &disks {
        println!("{:?}: {:?}", disk.name(), disk.usage());
    }
}
# Ok(())
# }
```

## Almacenamiento rápido en macOS

`with_fast_storage()` activa una ruta rápida solo en macOS cuando `storage`
está activado: omite `kCFURLVolumeAvailableCapacityForImportantUsageKey` y usa
`kCFURLVolumeAvailableCapacityKey`. El resto de campos y la ruta exacta por
defecto no cambian; la opción se ignora fuera de macOS y no la activan
`default()` ni `everything()`.

```rust,no_run
# fn main() -> Result<(), Box<dyn std::error::Error>> {
use sinf::disk::{DiskRefreshKind, Disks};

let refresh = DiskRefreshKind::nothing()
    .with_storage()
    .with_fast_storage();
let disks = Disks::new_with_refreshed_list_specifics(refresh)?;
println!("{} discos", disks.len());
# Ok(())
# }
```
