# Reading disk information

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

For read/write counters, keep the `Disks` instance and refresh it periodically:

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

## Fast storage on macOS

`with_fast_storage()` opts into a macOS-only fast path when `storage` is
enabled: it skips `kCFURLVolumeAvailableCapacityForImportantUsageKey` and uses
`kCFURLVolumeAvailableCapacityKey` instead. All other fields and the default
exact path stay unchanged; the option is ignored outside macOS and is not
enabled by `default()` or `everything()`.

```rust,no_run
# fn main() -> Result<(), Box<dyn std::error::Error>> {
use sinf::disk::{DiskRefreshKind, Disks};

let refresh = DiskRefreshKind::nothing()
    .with_storage()
    .with_fast_storage();
let disks = Disks::new_with_refreshed_list_specifics(refresh)?;
println!("{} disks", disks.len());
# Ok(())
# }
```
