# Refresh kinds

`RefreshKind` selecciona qué refresca un `System`. Empieza en `nothing` y añade
solo lo necesario, o usa `everything`:

```rust,no_run
# fn main() -> Result<(), Box<dyn std::error::Error>> {
use sinf::system::{
    CpuRefreshKind, MemoryRefreshKind, ProcessRefreshKind, ProcessesToUpdate,
    RefreshKind, System, UpdateKind,
};

let mut sys = System::new_with_specifics(
    RefreshKind::nothing()
        .with_memory(MemoryRefreshKind::everything())
        .with_cpu(CpuRefreshKind::everything())
        .with_processes(ProcessRefreshKind::nothing().with_exe(UpdateKind::OnlyIfNotSet)),
)?;

sys.refresh_processes_specifics(
    ProcessesToUpdate::All,
    true,
    ProcessRefreshKind::nothing().with_cmd(UpdateKind::Always),
);
# Ok(())
# }
```

`UpdateKind::OnlyIfNotSet` evita búsquedas costosas cuando el valor ya se
conoce; `UpdateKind::Always` fuerza el refresco. `Disks`, `Networks`, `Users`,
`Groups`, `Components` y `Gpus` usan `refresh` directamente.
`Hardware::new_with_specifics(HardwareRefreshKind)` selecciona secciones de
inventario; `Networks::new_with_refreshed_addresses()` y
`Gpus::new_with_refreshed_names()` crean instantáneas solo de direcciones y solo
de nombres.
