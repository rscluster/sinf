# Guía de uso de sinf

Esta es la guía completa de principio a fin para usar `sinf`. Cubre la API
pública, el modelo de refresco, las features opcionales y los límites por
plataforma. Para un resumen de métodos, consulta la
[referencia de la API](api.md); para ejemplos centrados por dominio, consulta
los snippets enlazados al final.

La fuente de verdad es siempre el código en `src/`.

## Instalación

```toml
[dependencies]
sinf = "0.1.3"
```

Las features por defecto son `system`, `disk`, `component`, `gpu`, `network`,
`user` y `hardware`. Para compilar solo lo necesario:

```toml
[dependencies]
sinf = { version = "0.1.3", default-features = false, features = ["system", "disk"] }
```

| Feature | Por defecto | Añade |
|---|---|---|
| `system` | sí | `System`, CPU, memoria, procesos (límites, capabilities, cgroups), topología, pressure, detalles de proceso y virtualización |
| `disk` | sí | Discos, montajes, particiones, salud, inodos e I/O |
| `component` | sí | Sensores de temperatura y componentes |
| `gpu` | sí | Identidad, uso y memoria de GPU |
| `network` | sí | Interfaces, direcciones, tráfico, detalles de enlace, vecinos, rutas, DNS, sockets y wireless |
| `user` | sí | Usuarios y grupos locales |
| `hardware` | sí | Firmware, ranuras de memoria SMBIOS, PCI/PCIe, USB, suministros de energía, sensores, pantallas y almacenamiento |
| `serde` | no | `Serialize`/`Deserialize` para los tipos soportados |
| `multithread` | no | Refresco y recolección de detalles en paralelo con `rayon` |
| `apple-sandbox` | no | Evita APIs restringidas por Apple |
| `linux-tmpfs` | no | Incluye puntos de montaje `tmpfs` en la lista de discos |
| `debug` | no | Salida de depuración extra mediante `sinf_debug!` |
| `fuzzing` | no | Helpers ocultos para el harness `fuzz/`; no es API pública |

Activa features opcionales directamente:

```toml
[dependencies]
sinf = { version = "0.1.3", features = ["serde", "multithread"] }
```

## Modelo mental

`sinf` devuelve instantáneas tipadas:

- `System` contiene el estado refrescable de CPU, memoria y procesos.
- `Disks`, `Components`, `Gpus`, `Networks`, `Users` y `Groups` son
  colecciones con sus propios constructores y métodos `refresh`.
- `Hardware` es una instantánea de inventario con `Hardware::new_with_specifics(HardwareRefreshKind)` para secciones selectivas y `Hardware::refresh` para recargar.
- `Motherboard` y `Product` exponen identidad estática de placa y producto.

Los constructores que pueden fallar devuelven `Result<T, sinf::Error>`:

- `Error::Unsupported`: el objetivo o la feature no puede dar la información.
- `Error::Io`: error de E/S leyendo la fuente subyacente.
- `Error::Other`: cualquier otro error del backend.

Si un refresco falla, se conserva la instantánea anterior en lugar de hacer
panic.

## Inicio rápido

```rust,no_run
# fn main() -> Result<(), Box<dyn std::error::Error>> {
use sinf::system::{RefreshKind, System};

let mut sys = System::new_with_specifics(RefreshKind::everything())?;
sys.refresh_all();

println!("{} {}", System::name()?, System::long_os_version()?);
println!("RAM: {} / {} bytes", sys.used_memory(), sys.total_memory());

for (pid, process) in sys.processes() {
    println!("{pid}: {:?}", process.name());
}
# Ok(())
# }
```

Mantén una instancia de `System` viva durante toda la vida del programa. Los
valores basados en diferencias (uso de CPU, uso de CPU por proceso, deltas de
red) necesitan dos refrescos.

## Modelo de refresco

`RefreshKind` selecciona qué refresca un `System`. Empieza en `nothing` y añade
solo lo necesario, o usa `everything`:

```rust,no_run
# fn main() -> Result<(), Box<dyn std::error::Error>> {
use sinf::system::{
    CpuRefreshKind, MemoryRefreshKind, ProcessRefreshKind, ProcessesToUpdate, RefreshKind,
    System, UpdateKind,
};

let mut sys = System::new_with_specifics(
    RefreshKind::nothing()
        .with_memory(MemoryRefreshKind::everything())
        .with_cpu(CpuRefreshKind::everything())
        .with_processes(
            ProcessRefreshKind::nothing()
                .with_memory()
                .with_cpu()
                .with_disk_usage()
                .with_exe(UpdateKind::OnlyIfNotSet),
        ),
)?;

std::thread::sleep(sinf::system::MINIMUM_CPU_UPDATE_INTERVAL);
sys.refresh_processes_specifics(
    ProcessesToUpdate::All,
    true,
    ProcessRefreshKind::nothing().with_tasks(),
);
# Ok(())
# }
```

Puntos importantes:

- Cada `*RefreshKind` tiene `nothing()`, `everything()`, `with_*`, `without_*` y
  getters. `UpdateKind` selecciona `Never`, `Always` u `OnlyIfNotSet` para
  campos costosos como `exe`, `cmd`, `cwd`, `root`, `environ` y `user`.
- `ProcessRefreshKind::everything()` no activa las tareas; añade
  `with_tasks()` explícitamente. En Linux y Android los hilos son procesos de
  hilo.
- `ProcessesToUpdate::Some(&pids)` refresca solo los procesos indicados;
  `ProcessesToUpdate::All` refresca la lista completa.
- `remove_dead_processes` controla si se eliminan las entradas que ya no
  aparecen en la última lectura. Con `false`, las entradas muertas permanecen y
  devuelven `exists() == false`.
- El uso de CPU necesita dos muestras. Espera al menos
  `sinf::system::MINIMUM_CPU_UPDATE_INTERVAL` entre lecturas.
- `Disks`, `Networks`, `Components`, `Gpus`, `Users` y `Groups` mantienen su
  propio estado y exponen `refresh(...)`.

## Información del sistema

```rust,no_run
# fn main() -> Result<(), Box<dyn std::error::Error>> {
use sinf::system::{LoadAvg, Motherboard, Product, System};

println!("name: {}", System::name()?);
println!("kernel: {} ({})", System::kernel_long_version()?, System::kernel_version()?);
println!("os: {} / {}", System::os_version()?, System::long_os_version()?);
println!("distro: {} like {:?}", System::distribution_id(), System::distribution_id_like());
println!("host: {:?}", System::host_name()?);
println!("arch: {} physical cores: {:?}", System::cpu_arch(), System::physical_core_count()?);
println!("uptime: {} s, boot: {} s", System::uptime()?, System::boot_time()?);
println!("open files limit: {:?}", System::open_files_limit()?);

let LoadAvg { one, five, fifteen } = System::load_average()?;
println!("load: {one:.2} {five:.2} {fifteen:.2}");

let board = Motherboard::new()?;
println!("board: {:?} {:?}", board.name(), board.vendor_name());
println!("product: {}", Product::name()?);
# Ok(())
# }
```

Los métodos estáticos no dependen de una instancia `System` refrescada.
`Motherboard` también expone `version()`, `serial_number()` y `asset_tag()`;
`Product` también expone `family()`, `serial_number()`, `stock_keeping_unit()`,
`uuid()`, `version()` y `vendor_name()`.

## Memoria

```rust,no_run
# fn main() -> Result<(), Box<dyn std::error::Error>> {
use sinf::system::System;

let mut sys = System::new_all()?;
sys.refresh_memory();

println!("RAM total={} free={} available={} used={}",
    sys.total_memory(), sys.free_memory(), sys.available_memory(), sys.used_memory());
println!("swap total={} free={} used={}",
    sys.total_swap(), sys.free_swap(), sys.used_swap());

if let Some(limits) = sys.cgroup_limits() {
    println!("cgroup: total={} free={} free_swap={} rss={}",
        limits.total_memory, limits.free_memory, limits.free_swap, limits.rss);
}

let details = sys.memory_details();
println!("buffers={} cached={} shared={} slab_reclaimable={}",
    details.buffers, details.cached, details.shared, details.slab_reclaimable);

if let Some(huge) = details.huge_pages {
    println!("huge pages: total={} free={} reserved={} surplus={} size={} bytes",
        huge.total, huge.free, huge.reserved, huge.surplus, huge.size_bytes);
}

for (label, pressure) in [
    ("cpu", details.pressure.cpu),
    ("memory", details.pressure.memory),
    ("io", details.pressure.io),
] {
    if let Some(p) = pressure {
        println!("{label} pressure: {:.2}/{:.2}/{:.2} total={} us",
            p.avg10, p.avg60, p.avg300, p.total_micros);
    }
}

for node in &details.numa_nodes {
    println!("NUMA {}: total={} free={} used={} cpus={:?}",
        node.id, node.total, node.free, node.used, node.cpus);
}
for zram in &details.zram_devices {
    println!("{}: disk={} orig={} compressed={} memory={} algorithm={:?}",
        zram.name, zram.disksize, zram.orig_data_size, zram.compr_data_size,
        zram.mem_used_total, zram.algorithm);
}
for dimm in &details.modules {
    println!("EDAC {}: location={:?} size={:?} type={:?} corrected={:?} uncorrected={:?}",
        dimm.label.as_deref().unwrap_or("?"), dimm.location, dimm.size_bytes,
        dimm.memory_type, dimm.corrected_errors, dimm.uncorrected_errors);
}
# Ok(())
# }
```

Los campos de `MemoryDetails` son `total`, `free`, `available`, `used`,
`buffers`, `cached`, `shared`, `slab_reclaimable`, `swap_total`, `swap_free`,
`swap_used`, `huge_pages`, `pressure`, `numa_nodes`, `zram_devices` y `modules`.
`used` sigue `total - available`. `Pressure` expone `avg10`, `avg60`, `avg300` y
`total_micros`; `MemoryPressure` expone entradas opcionales `cpu`, `memory` e
`io`.

La instantánea extendida se lee de `/proc` y `/sys` en Linux y Android. Windows
rellena los totales básicos más `cached` desde `PERFORMANCE_INFORMATION`;
buffers, memoria compartida, PSI, NUMA, zram y EDAC quedan a cero o vacíos. Otras
plataformas devuelven los totales básicos con los campos extendidos a cero y
colecciones vacías.

## Cgroups y virtualización

`System::cgroup_details()` devuelve `CGroupDetails` para el proceso actual
(`version`, `path`, `controllers`, `memory`, `cpu`, `pids`, `io` y `pressure`).
`Process::cgroup()` devuelve la misma estructura para un proceso concreto. En
Linux y Android cgroup v2 está totalmente soportado; cgroup v1 es best effort
para memoria, CPU y pids, y la contabilidad I/O de v1 no se parsea. Los campos
no disponibles o ilimitados son `None`; otras plataformas devuelven `None`.

`System::virtualization()` devuelve `VirtualizationInfo { hypervisor,
container }`. La detección es best-effort: Linux/Android usa cadenas DMI,
archivos marcadores y rutas de cgroup; Windows usa cadenas de
firmware/registro, la firma de hipervisor de CPUID y variables de entorno; macOS
consulta `sysctl kern.hv_vmm_present`. No se ejecutan comandos externos ni se
consultan daemons o sockets. Las plataformas no soportadas devuelven campos
`None`.

## CPU

```rust,no_run
# fn main() -> Result<(), Box<dyn std::error::Error>> {
use sinf::system::System;

let mut sys = System::new_all()?;
std::thread::sleep(sinf::system::MINIMUM_CPU_UPDATE_INTERVAL);
sys.refresh_cpu_all();

println!("global: {:.1}%", sys.global_cpu_usage());
for cpu in sys.cpus() {
    println!("{} ({}) vendor={} {} MHz {:.1}%",
        cpu.name(), cpu.brand(), cpu.vendor_id(), cpu.frequency(), cpu.usage());
}

let details = sys.cpu_details();
println!("flags: {:?}", details.flags);
println!("temperature={:?} power={:?}",
    details.temperature_celsius, details.power_watts);

for socket in &details.sockets {
    for core in &socket.cores {
        println!("socket {} core {} cpus {:?}", socket.id, core.id, core.cpus);
    }
}
for cache in &details.caches {
    println!("L{} {} {} bytes shared by {:?}",
        cache.level, cache.kind, cache.size_bytes, cache.shared_cpus);
}
for state in &details.per_cpu {
    println!("cpu {}: governor={:?} min={:?} MHz max={:?} MHz temp={:?} power={:?}",
        state.cpu_index, state.governor, state.min_frequency_mhz,
        state.max_frequency_mhz, state.temperature_celsius, state.power_watts);
}
# Ok(())
# }
```

`Cpu` expone `name()`, `brand()`, `vendor_id()`, `frequency()` y `usage()`.
`CpuDetails` expone `flags`, `sockets`, `caches`, `per_cpu`,
`temperature_celsius`, `power_watts`, `vendor_id`, `model_name`, `family`,
`model`, `stepping` y `microcode`; `CpuSocket` expone `id` y `cores`;
`CpuCore` expone `id` y `cpus`; `CpuCache` expone `level`, `kind`,
`size_bytes` y `shared_cpus`; `CpuState` expone `cpu_index`, `governor`,
`min_frequency_mhz`, `max_frequency_mhz`, `temperature_celsius` y
`power_watts`.

Los flags, la topología, las cachés, los gobernadores, los rangos de
frecuencia, las temperaturas por CPU y la potencia del paquete se leen de
`/proc/cpuinfo` y `/sys` en Linux y Android. Las temperaturas por CPU se mapean
desde etiquetas `coretemp`/PECI cuando el driver las expone; la potencia del
paquete usa RAPL o hwmon. Windows lee flags vía CPUID, topología/cachés vía
`GetLogicalProcessorInformationEx`, frecuencias vía `CallNtPowerInformation`,
identidad de CPU (vendor/modelo), familia/modelo/stepping, la revisión de
microcódigo desde el registro del procesador, el nombre del plan de energía
activo como `governor`, el mínimo de throttle del plan como
`min_frequency_mhz` y, si está disponible, la temperatura de la zona térmica
ACPI. La temperatura por CPU y la potencia quedan en `None`. macOS rellena
`vendor_id` y `model_name` desde los datos sysctl de CPU y familia/modelo/
stepping/microcódigo cuando el kernel los expone (normalmente Macs Intel);
flags, topología, cachés y temperaturas quedan vacíos/`None`. Otras plataformas
devuelven la lista de CPUs construida con los datos básicos, con el resto de
campos extendidos vacíos.

## Procesos

```rust,no_run
# fn main() -> Result<(), Box<dyn std::error::Error>> {
use std::ffi::OsStr;
use sinf::system::{ProcessRefreshKind, ProcessesToUpdate, System};

let mut sys = System::new();
sys.refresh_processes_specifics(
    ProcessesToUpdate::All,
    true,
    ProcessRefreshKind::everything().with_tasks(),
);

for process in sys.processes_by_name(OsStr::new("rust")) {
    println!("{} {:?} {:?}", process.pid(), process.name(), process.status());
}

if let Some(process) = sys.processes().values().next() {
    println!("cmd={:?} exe={:?} cwd={:?} root={:?}",
        process.cmd(), process.exe(), process.cwd(), process.root());
    println!("parent={:?} session={:?} user={:?} group={:?}",
        process.parent(), process.session_id(), process.user_id(), process.group_id());
    println!("memory={} virtual={} cpu={:.1}% time={} ms",
        process.memory(), process.virtual_memory(),
        process.cpu_usage(), process.accumulated_cpu_time());
    println!("disk={:?} open_files={:?} limit={:?} tasks={:?} thread={:?}",
        process.disk_usage(), process.open_files(), process.open_files_limit(),
        process.tasks(), process.thread_kind());
    if let Some(limits) = process.cgroup_limits() {
        println!("cgroup rss={} total={}", limits.rss, limits.total_memory);
    }
    if let Some(usage) = process.gpu_usage() {
        println!("gpu usage={usage}% memory={:?}", process.gpu_memory());
    }

    // Solo Linux y Android; `None` cuando `/proc` no es accesible.
    println!("open files: {:?}", process.open_files_list());
    println!("priority={:?} nice={:?} affinity={:?}",
        process.priority(), process.nice(), process.affinity());
    if let Some(io) = process.io() {
        println!("io read={} write={} rchar={} wchar={} syscr={} syscw={} canceled={}",
            io.read_bytes, io.write_bytes, io.rchar, io.wchar,
            io.syscr, io.syscw, io.canceled_write_bytes);
    }
    for namespace in process.namespaces().unwrap_or_default() {
        println!("namespace {} inode={}", namespace.kind, namespace.inode);
    }
    println!("security context: {:?}", process.security_context());
    println!("socket inodes: {:?}", process.socket_inodes());
    if let Some(net) = process.network_usage() {
        println!("tcp: received={} acked={} sockets={}",
            net.received_bytes, net.transmitted_bytes, net.tcp_sockets);
    }
}
# Ok(())
# }
```

`ProcessRefreshKind` tiene interruptores para `cpu`, `disk_usage`, `memory`,
`user`, `cwd`, `root`, `environ`, `cmd`, `exe`, `tasks`, `gpu_usage` y
`gpu_memory`. Los métodos `user`, `cwd`, `root`, `environ`, `cmd` y `exe` usan
`UpdateKind`; el resto son booleanos. Cada interruptor tiene un getter y su
contrapartida `without_*`. `refresh_processes` usa un valor razonable por
defecto (memoria, CPU, uso de disco y `exe`), mientras que
`refresh_processes_specifics` permite elegir exactamente qué se lee.
`gpu_usage()` y `gpu_memory()` están disponibles con la feature `gpu`.

Señales y ciclo de vida:

```rust,no_run
# fn main() -> Result<(), Box<dyn std::error::Error>> {
use sinf::system::{Signal, System, SUPPORTED_SIGNALS};

let sys = System::new_all()?;
println!("supported signals: {:?}", SUPPORTED_SIGNALS);

if let Some(process) = sys.processes().values().next() {
    if let Some(sent) = process.kill_with(Signal::Term) {
        println!("signal sent: {sent}");
    }
    match process.kill_and_wait() {
        Ok(status) => println!("exited: {status:?}"),
        Err(error) => println!("could not kill: {error}"),
    }
}
# Ok(())
# }
```

`kill()` envía `Signal::Kill`; `kill_with()` devuelve `None` cuando la señal no
existe en la plataforma; `kill_and_wait()` y `kill_with_and_wait()` devuelven
`Result<Option<ExitStatus>, KillError>`. `wait()` solo espera. `ProcessStatus`,
`ThreadKind`, `KillError` y `Signal` son enums públicos; `KillError` implementa
`Display` y `Error`.

Los extras de proceso están pensados para Linux y Android, con un subconjunto
nativo en Windows:

- `open_files_list()` devuelve `Option<Vec<PathBuf>>` en Linux/Android y Windows
  (enumeración de handles).
- `priority()` y `nice()` devuelven `Option<i32>`; Windows devuelve la clase de
  prioridad nativa y un nice aproximado derivado de ella.
- `affinity()` devuelve las CPUs lógicas permitidas; Windows usa la máscara del
  grupo de procesadores actual.
- `io()` devuelve `ProcessIo` con `read_bytes`, `write_bytes`,
  `canceled_write_bytes`, `rchar`, `wchar`, `syscr` y `syscw`. Windows rellena
  los contadores de bytes desde `GetProcessIoCounters`.
- `namespaces()` devuelve entradas `ProcessNamespace { kind, inode }` en
  Linux/Android; Windows devuelve `None`.
- `security_context()` devuelve una etiqueta estilo AppArmor/SELinux en
  Linux/Android y el nivel de integridad del token en Windows (`Low`, `Medium`,
  `High`, ...).
- `socket_inodes()` devuelve inodos de socket en Linux/Android; Windows devuelve
  `None`.
- `network_usage()` devuelve `ProcessNetwork { received_bytes,
  transmitted_bytes, tcp_sockets }` en Linux/Android y Windows. Windows usa
  estadísticas extendidas TCP; la recolección de bytes normalmente requiere
  privilegios de administrador, mientras que `tcp_sockets` se rellena igualmente.
- `supplementary_groups()` devuelve la lista de grupos del proceso en
  Linux/Android y los SID de los grupos no deny-only del token en Windows.
- `thread_count()` devuelve el número de hilos en Linux/Android (desde `/proc`),
  Windows (desde la instantánea Toolhelp de procesos) y macOS (desde
  `proc_taskinfo.pti_threadnum`).
- `limits()`, `capabilities()`, `seccomp_mode()`, `no_new_privs()`,
  `oom_score()`, `oom_score_adj()`, `supplementary_groups()`, `cgroup_path()`
  y `cgroup()` son solo de Linux/Android (Windows rellena
  `supplementary_groups()`) y devuelven `None` en macOS y otras plataformas no
  soportadas.

`network_usage()` es **solo TCP**. Linux/Android leen `TCP_INFO` de los sockets
TCP IPv4/IPv6 propiedad del proceso; Windows lee estadísticas extendidas TCP. No
incluye tráfico UDP ni de sockets Unix. `transmitted_bytes` es el recuento de
bytes confirmados por TCP, no bytes crudos de la interfaz. `tasks()` está disponible en Linux, Android, Windows,
macOS, FreeBSD y NetBSD; las tareas están desactivadas salvo que uses
`with_tasks()`. En Linux y Android las tareas se exponen como procesos de hilo y
`thread_kind()` distingue hilos de kernel y de userland. En macOS las tareas son
los IDs de hilo de 64 bits de `PROC_PIDLISTTHREADS` y `Pid` tiene ancho
suficiente (64 bits) para almacenarlos. Otros detalles de proceso están
limitados por permisos de `/proc` y devuelven `None` cuando no están
disponibles.

## Discos

```rust,no_run
# fn main() -> Result<(), Box<dyn std::error::Error>> {
use sinf::disk::{DiskRefreshKind, Disks};

let mut disks = Disks::new_with_refreshed_list_specifics(
    DiskRefreshKind::default().without_network(),
)?;

for disk in &disks {
    println!("{:?} {:?} mounted at {:?}: {} / {} bytes",
        disk.name(), disk.kind(), disk.mount_point(),
        disk.available_space(), disk.total_space());
    println!("fs={:?} removable={} read_only={} usage={:?}",
        disk.file_system(), disk.is_removable(), disk.is_read_only(), disk.usage());

    for partition in disk.partitions() {
        println!("  partition {:?} number={:?} size={} mounted={:?} fs={:?}",
            partition.device, partition.number, partition.size_bytes,
            partition.mount_point, partition.file_system);
    }
    if let Some(health) = disk.health() {
        println!("  health={:?} temp={:?} wear={:?} hours={:?} model={:?}",
            health.healthy, health.temperature_celsius, health.wear_level_percent,
            health.power_on_hours, health.model);
    }
    if let Some(inodes) = disk.inodes() {
        println!("  inodes total={} free={} used={}", inodes.total, inodes.free, inodes.used);
    }
    println!("  mount options: {:?}", disk.mount_options());
    if let Some(io) = disk.io() {
        println!("  io read={} write={} read_ops={} write_ops={} time={} ms",
            io.read_bytes, io.write_bytes, io.read_operations,
            io.write_operations, io.io_time_ms);
    }
}

for partition in disks.partitions() {
    println!("all partitions: {:?} ({:?})", partition.device, partition.parent);
}
# Ok(())
# }
```

`Disk` expone `kind()`, `id()`, `name()`, `file_system()`, `mount_point()`,
`total_space()`, `available_space()`, `is_removable()`, `is_read_only()`,
`usage()`, `refresh()` y `refresh_specifics()`. `DiskUsage` contiene
`total_written_bytes`, `written_bytes`, `total_read_bytes` y `read_bytes`.
`Disks` expone `new()`, `new_with_refreshed_list()`,
`new_with_refreshed_list_specifics()`, `refresh(remove_not_listed_disks)`,
`refresh_specifics(...)` y `partitions()`.

`DiskRefreshKind::default()` activa `kind`, `storage` e `io_usage`, y deja
`network` y `fast_storage` desactivados. `everything()` activa los cuatro
primeros, no `fast_storage`. Los montajes de red (CIFS/NFS/autofs) se excluyen
por defecto; activar `network` puede colgar en Linux con montajes CIFS/NFS hard.
La feature `linux-tmpfs` incluye puntos de montaje `tmpfs`.

Para una consulta de capacidad más rápida en macOS, activa
`DiskRefreshKind::nothing().with_storage().with_fast_storage()` (o llama a
`with_fast_storage()` sobre cualquier refresh kind). Esa ruta usa
`kCFURLVolumeAvailableCapacityKey` en lugar de la costosa
`kCFURLVolumeAvailableCapacityForImportantUsageKey`, así que `available_space()`
es capacidad disponible simple y no capacidad disponible para uso importante.
El resto de campos y la ruta exacta por defecto no cambian; fuera de macOS el
flag se ignora.

En Linux, Android y Windows, `partitions()` devuelve entradas `Partition` con
`name`, `device`, `parent`, `number`, `start_sector`, `size_bytes`, `read_only`,
`mount_point`, `file_system` y `mount_options`. `health()` devuelve
`DiskHealth`; `mount_options()` devuelve strings; `io()` devuelve `DiskIo`.
Windows obtiene las particiones del layout del disco físico, la salud desde
`IOCTL_STORAGE_QUERY_PROPERTY`, SMART ATA o el log de salud NVMe, y las opciones
de montaje desde los flags de capacidad del volumen. `inodes()` sigue siendo
solo Linux/Android y devuelve `None` en Windows. Otras plataformas devuelven
vectores vacíos o `None`.

`DiskHealth` combina datos de sysfs con lecturas SMART nativas cuando es
posible. Sus campos son `healthy`, `temperature_celsius`, `wear_level_percent`,
`power_on_hours`, `reallocated_sectors`, `pending_sectors`, `media_errors`,
`model`, `serial` y `firmware`. `DiskIo` contiene `read_bytes`, `write_bytes`,
`read_operations`, `write_operations`, `io_time_ms` y `weighted_io_time_ms`.
`InodeUsage` contiene `total`, `free` y `used`.

Aviso sobre SMART: los datos de salud de sysfs se leen primero y pueden
funcionar sin privilegios especiales. Las lecturas SMART nativas (NVMe Get Log
Page o ATA SMART READ DATA) abren `/dev/<device>` y emiten ioctls; normalmente
esto requiere root, o acceso de lectura al dispositivo de bloque más
`CAP_SYS_RAWIO`. Sin ese acceso, los campos exclusivos de SMART quedan en `None`,
mientras que los campos derivados de sysfs todavía pueden devolverse.

## Red

```rust,no_run
# fn main() -> Result<(), Box<dyn std::error::Error>> {
use sinf::network::Networks;

let mut networks = Networks::new_with_refreshed_list()?;

for (name, data) in &networks {
    println!("{} state={} mtu={} mac={}",
        name.to_string_lossy(), data.operational_state(), data.mtu(), data.mac_address());
    println!("  received={} total={} transmitted={} total={}",
        data.received(), data.total_received(),
        data.transmitted(), data.total_transmitted());
    for ip in data.ip_networks() {
        println!("  ip {ip}");
    }
    if let Some(wireless) = data.wireless() {
        println!("  ssid={:?} signal={:?} dBm quality={:?} freq={:?} MHz",
            wireless.ssid, wireless.signal_dbm,
            wireless.link_quality, wireless.frequency_mhz);
    }
}

for route in networks.routes() {
    println!("route {} -> {} via {} metric={:?} prefix={:?}",
        route.interface, route.destination, route.gateway,
        route.metric, route.prefix_length);
}
for dns in networks.dns_servers() {
    println!("dns {dns}");
}
for connection in networks.connections() {
    println!("{} {} -> {} state={} inode={} uid={:?}",
        connection.protocol, connection.local_address, connection.remote_address,
        connection.state, connection.inode, connection.uid);
}

std::thread::sleep(std::time::Duration::from_secs(1));
networks.refresh(true);
# Ok(())
# }
```

`Networks` es un mapa de nombre de interfaz (`OsString`) a `NetworkData` e
implementa `Deref<Target = HashMap<OsString, NetworkData>>` además de
`IntoIterator` para `&Networks`. `NetworkData` expone contadores de
bytes/paquetes/errores, `mac_address`, `ip_networks`, `mtu`,
`transmit_link_speed`, `receive_link_speed` y `operational_state`. Los
contadores delta (`received`, `transmitted`, ...) necesitan dos refrescos; los
totales (`total_received`, ...) son acumulados.
`Networks::new_with_refreshed_addresses()` devuelve nombres de interfaz, MACs y
redes IP sin contadores de enlace ni detalles wireless; en Linux y Android usa
una sola pasada `getifaddrs`, mientras otras plataformas caen a
`new_with_refreshed_list()`.

`MacAddr` envuelve `[u8; 6]`, expone `UNSPECIFIED` e `is_unspecified()`, parsea
desde strings e implementa `Display`. `IpNetwork` expone `addr` y `prefix`,
parsea desde `dirección/prefijo` e implementa `Display`.
`InterfaceOperationalState` refleja RFC 2863 e implementa `Display`.

En Linux, Android y Windows, `routes()` devuelve entradas `Route` IPv4/IPv6 con
`destination`, `gateway`, `interface`, `metric`, `prefix_length` y `flags`;
`dns_servers()` lee los servidores DNS configurados, `connections()` devuelve
sockets TCP y UDP (IPv4 e IPv6) abiertos y `neighbors()` devuelve entradas
`Neighbor` ARP/NDP (`ip`, `mac_address`, `interface`, `state`, `is_router`).
Linux/Android usan netlink `RTM_GETNEIGH` con fallback a `/proc/net/arp`;
Windows usa `GetIpNetTable2` para IPv4 e IPv6; macOS lee mensajes de ruta
`NET_RT_FLAGS`/`RTF_LLINFO` (las entradas resueltas se mapean a `Reachable`, las
que no tienen MAC a `Incomplete`, y los routers se marcan con `RTF_ROUTER`). En
Linux/Android `connections()` también lista sockets Unix. Los campos de `Connection` son `protocol`,
`local_address`, `remote_address`, `state`, `inode` y `uid`. Las conexiones Unix
usan el protocolo `unix`, una ruta de socket o `(unnamed)` como dirección local,
dirección remota vacía, estados de conexión Unix y `uid: None`. Windows no
expone inodos de socket ni UIDs numéricos, así que `inode` es `0` y `uid` es
`None`. `NetworkData` también expone detalles de enlace: `duplex()`,
`carrier()`, `carrier_changes()`, contadores de paquetes descartados/multicast/
colisiones y errores FIFO. Linux/Android los leen de `/sys/class/net`; Windows
rellena `carrier()` y los contadores de descartes desde `MIB_IF_ROW2` y deja el
resto en `None`/`0`; macOS rellena `carrier()` desde `IFF_RUNNING`,
`rx_dropped()` desde `ifi_iqdrops`, `tx_dropped()` desde `ifmd_snd_drops`, más
los contadores multicast y de colisiones, mientras `duplex()` y
`carrier_changes()` quedan en `None` y los errores FIFO en `0`.
`NetworkData::wireless()` devuelve `WirelessInfo` con `ssid`, `signal_dbm`,
`link_quality` y `frequency_mhz` mediante nl80211/wireless extensions en
Linux/Android y la API WLAN en Windows. Otras plataformas devuelven colecciones
vacías o `None`.

## Usuarios y grupos

```rust,no_run
# fn main() -> Result<(), Box<dyn std::error::Error>> {
use sinf::user::{Groups, Users};

let users = Users::new_with_refreshed_list()?;
for user in &users {
    println!("{} id={:?} primary_group={:?}", user.name(), user.id(), user.group_id());
    for group in user.groups() {
        println!("  group {} ({:?})", group.name(), group.id());
    }
}
if let Some(user) = users.get_user_by_id(users[0].id()) {
    println!("lookup: {}", user.name());
}

let groups = Groups::new_with_refreshed_list()?;
for group in &groups {
    println!("{} ({:?})", group.name(), group.id());
}
# Ok(())
# }
```

`User` expone `id()`, `group_id()`, `name()` y `groups()`. `Group` expone `id()`
y `name()`. `Users` y `Groups` exponen `new()`, `new_with_refreshed_list()`,
`refresh()` y acceso tipo slice; `Users::get_user_by_id()` resuelve un UID
cuando la base de usuarios está cargada. `Uid` y `Gid` viven en
`sinf::common`, implementan `Deref`, `Display`, `FromStr` y `TryFrom<usize>`
cuando la plataforma lo permite. En Windows ambos envuelven un security
identifier (SID); `Group::id()` es el SID del grupo y `User::group_id()` devuelve
`Some(SID)` cuando se puede resolver el grupo primario.

## Componentes

```rust,no_run
# fn main() -> Result<(), Box<dyn std::error::Error>> {
use sinf::component::Components;

let mut components = Components::new_with_refreshed_list()?;
for component in &components {
    println!("{} id={:?} temp={:?} max={:?} critical={:?}",
        component.label(), component.id(), component.temperature(),
        component.max(), component.critical());
}
components.refresh(true);
# Ok(())
# }
```

`Component` expone `temperature()`, `max()`, `critical()`, `label()`, `id()` y
`refresh()`. Los valores son `None` cuando la plataforma o el driver no exponen
el sensor. `Components` soporta `new()`, `new_with_refreshed_list()`,
`refresh(remove_not_listed_components)` y acceso tipo slice.

## GPUs

```rust,no_run
# fn main() -> Result<(), Box<dyn std::error::Error>> {
use sinf::gpu::Gpus;

let gpus = Gpus::new_with_refreshed_list()?;
for gpu in &gpus {
    println!("pci={} vendor={:?} model={:?} usage={:?}% memory={:?}/{:?}",
        gpu.pci(), gpu.vendor(), gpu.model(), gpu.usage(),
        gpu.used_memory(), gpu.total_memory());
}
# Ok(())
# }
```

`Gpu` expone `pci()`, `vendor()`, `model()`, `usage()`, `total_memory()` y
`used_memory()`; las GPUs se comparan y ordenan por dirección PCI. `PCI` expone
`domain`, `bus`, `device` y `function`, implementa `Display` y `FromStr`, y
acepta la dirección sintética de las M-series. `Gpus` soporta `new()`,
`new_with_refreshed_list()`, `new_with_refreshed_names()`,
`refresh(remove_not_listed_gpus)` y acceso tipo slice.
`new_with_refreshed_names()` rellena solo nombres de vendor/modelo (uso y
memoria quedan en `None`); en Linux y Android resuelve dispositivos PCI de
clase display y nombres de `pci.ids` sin inicializar NVML/Vulkan, y otras
plataformas caen a `new_with_refreshed_list()`.

El soporte de GPU depende de la plataforma y de los drivers. Las GPUs Apple
M-series usan una dirección PCI sintética. Los nombres de vendor salen de la
[tabla de IDs PCI](reference/pci-vendor-ids.md).

## Inventario hardware

```rust,no_run
# fn main() -> Result<(), Box<dyn std::error::Error>> {
use sinf::hardware::Hardware;

let mut hardware = Hardware::new()?;

if let Some(bios) = &hardware.bios {
    println!("BIOS: {:?} {:?} {:?}", bios.vendor, bios.version, bios.release_date);
}
if let Some(board) = &hardware.board {
    println!("board: {:?} {:?} {:?}", board.vendor, board.name, board.version);
}
if let Some(chassis) = &hardware.chassis {
    println!("chassis: {:?} {:?} {:?}", chassis.vendor, chassis.kind, chassis.serial);
}
for dimm in &hardware.memory_devices {
    println!("RAM {:?}: {:?} bytes {:?} {:?}",
        dimm.locator, dimm.size_bytes, dimm.memory_type, dimm.part_number);
}
for pci in &hardware.pci_devices {
    println!("PCI {} {:04x}:{:04x} class={:#x} driver={:?}",
        pci.address, pci.vendor_id, pci.device_id, pci.class, pci.driver);
}
for usb in &hardware.usb_devices {
    println!("USB {:04x}:{:04x} bus={} device={} product={:?} driver={:?}",
        usb.vendor_id, usb.product_id, usb.bus, usb.device, usb.product, usb.driver);
}
for battery in &hardware.batteries {
    println!("battery {} status={:?} capacity={:?}% health={:?}",
        battery.name, battery.status, battery.capacity, battery.health);
}
for supply in &hardware.power_supplies {
    println!("power {:?} {} online={:?} present={:?} capacity={:?}",
        supply.kind, supply.name, supply.online, supply.present, supply.capacity);
}
for sensor in &hardware.sensors {
    println!("sensor {:?} {} {} = {} min={:?} max={:?} critical={:?} alarm={:?}",
        sensor.kind, sensor.device, sensor.label, sensor.value,
        sensor.min, sensor.max, sensor.critical, sensor.alarm);
}
for display in &hardware.displays {
    println!("display {} {:?} {:?} {}x{} mm", display.name, display.manufacturer,
        display.model, display.width_mm.unwrap_or(0), display.height_mm.unwrap_or(0));
}
for storage in &hardware.storage_devices {
    println!("storage {} {:?} {} bytes removable={} rotational={}",
        storage.name, storage.model, storage.size_bytes,
        storage.removable, storage.rotational);
}
for network in &hardware.network_devices {
    println!("net {} bus={:?} wireless={} usb={:?} pci={:?}",
        network.name, network.bus_type, network.is_wireless,
        network.usb, network.pci_address);
}

hardware.refresh();
# Ok(())
# }
```

Los campos de `Hardware` son `bios`, `board`, `chassis`, `memory_devices`,
`network_devices`, `pci_devices`, `usb_devices`, `batteries`, `power_supplies`,
`sensors`, `displays` y `storage_devices`. `Hardware::refresh()` recarga la
instantánea y conserva la anterior si la recarga falla.
`Hardware::new_with_specifics(HardwareRefreshKind)` carga solo las secciones
seleccionadas. Construye el kind desde `HardwareRefreshKind::nothing()` o
`everything()` con `with_firmware()`, `with_memory_devices()`,
`with_network_devices()`, `with_pci_devices()`, `with_usb_devices()`,
`with_power_supplies()`, `with_sensors()`, `with_displays()` y
`with_storage_devices()` (cada uno con su `without_*` y getter). Linux y Android
ejecutan solo esos loaders; Windows, macOS y los backends stub delegan en el
`Hardware::new()` completo.

- Campos de `Bios`: `vendor`, `version`, `release_date`.
- Campos de `Board`: `vendor`, `name`, `version`, `serial`, `asset_tag`.
- Campos de `Chassis`: `vendor`, `kind`, `serial`, `asset_tag`.
- Campos de `MemoryDevice`: `locator`, `bank`, `is_populated`, `size_bytes`,
  `speed_mts`, `configured_speed_mts`, `memory_type`, `form_factor`,
  `manufacturer`, `serial`, `part_number`.
- Campos de `PciDevice`: `address`, `vendor_id`, `device_id`, `class`,
  `subsystem_vendor_id`, `subsystem_device_id`, `revision`, `driver`,
  `current_link_speed_gtps`, `current_link_width`, `max_link_speed_gtps`,
  `max_link_width`, `numa_node`, `iommu_group`.
- Campos de `UsbDevice`: `bus`, `device`, `vendor_id`, `product_id`,
  `manufacturer`, `product`, `serial`, `class`, `speed`, `version`, `driver`.
- Campos de `Battery`: `name`, `status`, `capacity`, `energy_now`,
  `energy_full`, `power_draw`, `voltage`, `cycle_count`, `health`,
  `manufacturer`, `model`, `serial`, `technology`.
- Campos de `PowerSupply`: `name`, `kind`, `status`, `online`, `present`,
  `capacity`, `capacity_level`, contadores de energía/carga/potencia/corriente/
  voltaje, tiempos restantes, `cycle_count`, `health`, `manufacturer`, `model`,
  `serial`, `technology`, `scope` y `temperature_celsius`; `PowerSupplyKind` es
  `Battery`, `Ups`, `Mains`, `Usb`, `Wireless`, `Unknown` u `Other(String)`.
- Campos de `Sensor`: `id`, `device`, `label`, `kind`, `value`, `min`, `max`,
  `critical`, `alarm`; `SensorKind` es `Temperature`, `Fan`, `Voltage`,
  `Current`, `Power`, `Humidity`, `Pwm`, `Energy` u `Other`.
- Campos de `Display`: `name`, `manufacturer`, `product_code`, `serial`, `week`,
  `year`, `width_mm`, `height_mm`, `model`.
- Campos de `StorageDevice`: `name`, `path`, `model`, `serial`, `firmware`,
  `vendor`, `size_bytes`, `removable`, `rotational`.
- Campos de `NetworkDevice`: `name`, `driver`, `pci_address`, `virtual_device`,
  `bus_type`, `usb`, `is_wireless`.

`NetworkBusType` es `Pci`, `Usb`, `Platform`, `Virtual` u `Other`.
`NetworkDevice.usb` es el `UsbNetworkInfo` correlacionado (`bus`, `device`,
`vendor_id`, `product_id`, `manufacturer`, `product`, `serial`) cuando la
interfaz va por USB; los dispositivos USB que no son de red no se añaden a la
lista. Las interfaces inalámbricas se marcan con `is_wireless`.

El inventario hardware está implementado por el backend Linux en Linux y
Android, por el backend Windows y parcialmente en macOS. En Android faltan
muchas fuentes de firmware, DMI, EDID y hwmon, así que el inventario tiene
cobertura parcial y a menudo es escaso. Windows usa SMBIOS, SetupAPI y Win32 y
deja vacías las secciones que el hipervisor omite. macOS rellena
`power_supplies` y `batteries` mediante IOKit.ps y `sensors` con sensores de
temperatura del backend SMC/HID existente cuando la feature `component` está
activa; firmware, PCI, USB, pantallas y almacenamiento quedan vacíos. iOS,
FreeBSD y NetBSD devuelven `Error::Unsupported`. Si faltan permisos o drivers,
los campos o listas quedan vacíos; no falla la instantánea completa.

## serde

```rust,ignore
# fn main() -> Result<(), Box<dyn std::error::Error>> {
use sinf::system::System;

let mut sys = System::new_all()?;
sys.refresh_all();

let json = serde_json::to_string_pretty(&sys)?;
println!("{json}");
# Ok(())
# }
```

Con la feature `serde`, las instantáneas en vivo implementan `Serialize`:
`System`, `Process`, `Cpu`, `Disk`, `Component`, `Gpu`, `NetworkData`, `User`,
`Group`, `Motherboard`, `Product` y las colecciones. `Hardware` y los tipos de
valor implementan `Serialize` y `Deserialize`, incluidos `MemoryDetails`,
`CpuDetails`, `Partition`, `DiskHealth`, `DiskIo`, `InodeUsage`, `Route`,
`Connection`, `WirelessInfo`, `LinkDuplex`, `Neighbor`, `NeighborState`,
`ProcessIo`, `ProcessNamespace`, `ProcessNetwork`, `ProcessLimit`,
`ProcessLimits`, `ProcessCapabilities`, `CGroupDetails`, `CGroupMemory`,
`CGroupCpu`, `CGroupPids`, `CGroupIo`, `VirtualizationInfo`, `MacAddr`,
`IpNetwork`, `PCI`, `DiskKind`, `Signal`, `ProcessStatus`, `ThreadKind`,
`KillError`, `DiskUsage`, `LoadAvg`, `CGroupLimits`, `PowerSupply`,
`PowerSupplyKind`, `Sensor`, `SensorKind` y el resto de tipos del inventario
hardware.

`Networks` se serializa como un objeto indexado por nombre de interfaz. `Pid`
siempre es un número JSON; `Uid` y `Gid` son strings JSON. Los valores no
disponibles son `null`. La serialización de `Process` incluye `environ`, `exe`,
`cwd` y `root`, que pueden contener datos sensibles del host; redáctalos antes
de escribir logs o compartir instantáneas. Consulta
[soporte de serde](serde.md) para los nombres estables y las notas de
privacidad.

## Hilos

Las instantáneas son `Send` y `Sync` en las plataformas soportadas, pero el
estado opaco de plataforma puede imponer restricciones adicionales. La feature
`multithread` activa refrescos y recolección de detalles en paralelo cuando el
backend expone trabajo independiente y el volumen es suficiente. Todos los
backends usan `rayon`, incluido Windows. Los colectores pequeños siguen siendo
secuenciales para evitar el coste de hilos. La feature no cambia la API pública.
El uso de CPU
y procesos sigue requiriendo al menos `MINIMUM_CPU_UPDATE_INTERVAL` entre lecturas.

## Limitaciones por plataforma

| Plataforma | Dominios básicos | Detalles extendidos de sistema/disco/red/proceso | Inventario hardware |
|---|---|---|---|
| Linux | Sí | Sí | Sí |
| Android | Sí | Sí | Parcial |
| Raspberry Pi (Linux) | Sí | Sí | Sí |
| macOS | Sí | Backend nativo parcial (suministros, sensores, detalles de enlace, vecinos, tareas/número de hilos, identidad de CPU, virtualización); campos no soportados vacíos o `None` | Parcial (suministros/baterías IOKit.ps, sensores de temperatura SMC/HID) |
| iOS | Sí | No; valores básicos, colecciones vacías o `None` | `Error::Unsupported` |
| Windows | Sí | Backend nativo parcial; campos no soportados vacíos o `None` | Parcial (SMBIOS/SetupAPI/Win32) |
| FreeBSD / NetBSD | Sí | No; valores básicos, colecciones vacías o `None` | `Error::Unsupported` |

Notas adicionales:

- Los detalles extendidos de memoria (huge pages, PSI, NUMA, zram, EDAC), CPU
  (flags, topología, cachés, gobernadores, frecuencias, temperatura, potencia,
  identidad y microcódigo), discos (particiones, salud/SMART, inodos, opciones
  de montaje, I/O), suministros de energía/UPS, umbrales/humedad/energía/PWM de
  solo lectura de sensores hwmon, red (detalles de enlace, vecinos ARP/NDP,
  rutas, DNS, conexiones, wireless), cgroup v2 detallado (v1 best effort),
  procesos (límites, capabilities, seccomp, no_new_privs, OOM, grupos
  suplementarios, número de hilos, lista de ficheros abiertos,
  priority/nice/affinity, I/O, namespaces, contexto de seguridad, inodos de
  socket, ruta de cgroup y uso de red TCP), extras de inventario SMBIOS/PCIe y
  detección de virtualización/contenedores son implementaciones de Linux y
  Android. Windows ofrece un subconjunto nativo: caché de memoria,
  flags/topología/cachés/frecuencia/identidad/microcódigo de CPU, particiones,
  salud SMART, opciones de montaje, I/O de disco, rutas, DNS, conexiones
  TCP/UDP, WLAN, vecinos ARP/NDP, carrier/descartes de enlace, ranuras SMBIOS
  vacías, enlace PCIe/NUMA, prioridad/nice/afinidad/I/O/integridad/grupos
  suplementarios/número de hilos de procesos, suministros de energía y
  detección de virtualización. macOS ofrece un subconjunto nativo:
  suministros/baterías, sensores de temperatura, contadores de carrier/
  descartes/multicast/colisiones, vecinos ARP/NDP, tareas y número de hilos de
  64 bits, identidad de CPU y detección de hipervisor. Los campos no soportados
  devuelven valores básicos, colecciones vacías o `None`. iOS, FreeBSD y NetBSD
  usan el fallback básico.
- `Process::network_usage()` es solo TCP. No incluye tráfico UDP ni de sockets
  Unix, aunque `Networks::connections()` sí lista esos sockets. En Windows,
  activar la recolección de bytes con `SetPerTcpConnectionEStats` normalmente
  requiere privilegios de administrador; `tcp_sockets` se rellena igualmente.
- `Disk::health()` puede devolver datos de sysfs sin root, pero los campos SMART
  nativos normalmente requieren root o acceso equivalente al dispositivo crudo.
- Los montajes de red se excluyen de la lista de discos por defecto. Activar
  `DiskRefreshKind::with_network()` puede colgar en Linux con montajes
  CIFS/NFS hard.
- Los contenedores y WSL pueden no exponer los dispositivos `hwmon`, `thermal`,
  DMI o EDID del host; los resultados pueden quedar vacíos o diferir del host.
- `apple-sandbox` evita APIs restringidas por Apple para builds de App Store;
  en macOS desactiva la enumeración de procesos, las señales y los sensores de
  componentes, mientras memoria, CPU, red y suministros vía IOKit.ps siguen
  disponibles.
- Los objetivos no soportados se rechazan en tiempo de compilación con un
  `compile_error!` claro.

## Comportamiento específico de Windows

Windows tiene un backend nativo en `src/platform/windows`. Todo el código
`unsafe` y las llamadas Win32/WMI/SetupAPI están bajo
`src/platform/windows/ffi/`; el resto del backend solo contiene parseo y mapeo
seguro.

### Inventario hardware

`Hardware::new()` devuelve `Ok` en Windows y rellena las secciones que el SO
expone:

- `bios`: SMBIOS tipo 0 (fabricante, versión, fecha).
- `board`: SMBIOS tipo 2. Algunos hipervisores no emiten el tipo 2, así que
  `board` puede ser `None` aunque el resto del inventario esté disponible.
- `chassis`: SMBIOS tipo 3 (fabricante, tipo de chasis, serial, asset tag).
- `memory_devices`: módulos instalados y ranuras vacías desde SMBIOS tipo 17
  (localización, banco, `is_populated`, tamaño, velocidad, velocidad
  configurada, tipo, factor de forma, fabricante, serial y part number).
- `pci_devices`: dispositivos PnP presentes con hardware ID `PCI\`. La
  dirección se formatea como `0000:bus:device.function` y vendor/device/
  subsistema/revisión se parsean del hardware ID. `class` se mapea desde la
  clase de dispositivo Windows cuando existe una equivalencia conocida. La
  velocidad/ancho de enlace PCIe actual y máximo y el nodo NUMA se leen de
  propiedades SetupAPI cuando Windows las expone; `iommu_group` queda en `None`.
- `usb_devices`: dispositivos PnP presentes con hardware ID `USB\`. Se
  exponen VID/PID, fabricante, descripción, serial (si aparece en el hardware
  ID) y la clave de driver. La clase/velocidad USB genérica no está disponible
  en las propiedades PnP y queda en `0`/`None`.
- `displays`: `EnumDisplayDevicesW` y su enumeración de monitores. El modelo y
  el fabricante/código PNP se leen del ID del monitor cuando existen; los
  campos exclusivos de EDID (semana, año, tamaño físico) quedan en `None`.
- `batteries` y `power_supplies`: estado de red eléctrica desde
  `GetSystemPowerStatus`, más detalles de la batería del sistema desde la
  interfaz de dispositivo de clase batería
  (`IOCTL_BATTERY_QUERY_TAG`/`IOCTL_BATTERY_QUERY_INFORMATION`/
  `IOCTL_BATTERY_QUERY_STATUS`) con fallback a `CallNtPowerInformation`:
  capacidades, voltaje, potencia/corriente, ciclos, química, fabricante, serial
  y temperatura cuando la batería los expone. Los suministros UPS, USB e
  inalámbricos no se enumeran en Windows.
- `storage_devices`: discos físicos (`\\.\PhysicalDriveN`) con modelo, serial,
  firmware, tamaño, flags removable y rotational.
- `network_devices`: interfaces físicas tras el mismo filtro de duplicados/
  virtuales que usa `Networks`, con el flag WLAN de la API WLAN.
- `sensors`: la zona térmica ACPI leída por WMI, cuando el firmware la expone,
  incluidos los puntos de disparo crítico y pasivo (`max`/`critical`) cuando WMI
  los reporta. Las VM normalmente no tienen zona térmica ACPI.

SMBIOS y SetupAPI normalmente no requieren elevación. Algunos campos
simplemente no existen en VM, contenedores o imágenes mínimas; el inventario se
devuelve igualmente con las secciones opcionales vacías.

### Sistema, memoria y CPU

`memory_details()` rellena `total`, `free`, `available`, `used`, swap y
`cached`. En Windows `free` es la memoria física disponible (la API estándar no
expone un valor separado de memoria libre). `buffers`, `shared`,
`slab_reclaimable`, PSI, NUMA, zram, EDAC y huge pages quedan a cero, `None` o
vacíos.

`cpu_details()` rellena:

- `flags` desde CPUID (x86/x86_64);
- `vendor_id`, `model_name`, `family`, `model` y `stepping` desde CPUID con
  fallback al registro (`ProcessorNameString`/`Identifier`);
- `microcode` desde el valor de registro `Update Revision`, formateado como
  `/proc/cpuinfo` en Linux (`0x...`);
- `sockets`, `cores` y `caches` desde `GetLogicalProcessorInformationEx`;
- `per_cpu` con frecuencia actual/máxima desde `CallNtPowerInformation`;
- `governor` con el nombre del plan de energía activo;
- `min_frequency_mhz` derivado del porcentaje mínimo de throttle del plan;
- `temperature_celsius` desde la zona térmica ACPI cuando WMI la expone.

La temperatura por CPU y la potencia de paquete quedan en `None`: Windows no
tiene una API estándar de temperatura por núcleo, y la potencia requiere
drivers/RAPL del fabricante o contadores que no están siempre disponibles.

`System::virtualization()` detecta hipervisores a partir de cadenas de firmware
SMBIOS/registro y de la firma de hipervisor de CPUID (por ejemplo `QEMU/KVM`,
`VMware`, `VirtualBox`, `Microsoft Hyper-V` o `Xen`). La detección de
contenedores es best-effort y comprueba marcadores de entorno conocidos
(`KUBERNETES_SERVICE_HOST`, `DOCKER_CONTAINER`, `CONTAINER_SANDBOX_MOUNT_POINT`
y los nombres de usuario por defecto de contenedores Windows); todo se ejecuta
sin comandos externos ni daemons.

### Discos

`Disk::partitions()` usa el layout del disco físico
(`IOCTL_DISK_GET_DRIVE_LAYOUT_EX`) y mapea cada partición a su volumen montado
(`IOCTL_STORAGE_GET_DEVICE_NUMBER`). Las unidades ópticas no reportan
particiones. `Disk::health()` usa el estado de gestión del almacenamiento, los
datos ATA SMART predict-failure y el log de salud NVMe cuando el dispositivo los
soporta. `Disk::mount_options()` expone los flags de capacidad del volumen y
`Disk::io()` los contadores de `DISK_PERFORMANCE`. `Disk::inodes()` devuelve
`None`: Windows no tiene tabla de inodos ni conteos `statvfs`.

### Red

`Networks::routes()` usa `GetIpForwardTable2`; `dns_servers()` usa
`GetAdaptersAddresses`; `connections()` usa `GetExtendedTcpTable` y
`GetExtendedUdpTable` para IPv4/IPv6; `neighbors()` usa `GetIpNetTable2` para
IPv4 e IPv6. Windows no expone inodos de socket ni UIDs numéricos, así que
`Connection::inode` es `0` y `Connection::uid` es `None`.
`NetworkData::wireless()` usa la API WLAN (SSID, calidad, dBm aproximados y
frecuencia del canal). `NetworkData::carrier()` mapea `MediaConnectState` y
`rx_dropped()`/`tx_dropped()` usan `InDiscards`/`OutDiscards` de `MIB_IF_ROW2`.
Duplex, contador de cambios de carrier, paquetes solo multicast, colisiones y
errores FIFO no los expone la API IP Helper de Windows y quedan en `None`/`0`.

### Procesos

Windows implementa `tasks()`, `open_files_list()`, `priority()`, un `nice()`
aproximado, `affinity()`, `io()` y `security_context()`:

- `open_files_list()` enumera handles con
  `NtQuerySystemInformation(SystemExtendedHandleInformation)`, identifica el
  tipo de objeto `File` de forma dinámica, duplica los handles y resuelve las
  rutas con `GetFinalPathNameByHandleW`.
- `priority()` es el valor crudo de `GetPriorityClass`; `nice()` es una
  aproximación basada en esa clase.
- `affinity()` cubre el grupo de procesadores actual.
- `io()` rellena los contadores de bytes desde `GetProcessIoCounters`; los
  contadores de syscalls quedan a cero.
- `security_context()` devuelve el nivel de integridad del token (`Low`,
  `Medium`, `High`, `System`, ...).
- `network_usage()` usa las estadísticas extendidas TCP. `tcp_sockets` se
  rellena para los sockets TCP del proceso. Activar la recolección de bytes con
  `SetPerTcpConnectionEStats` normalmente requiere privilegios de
  administrador; si falla, los contadores de bytes quedan a `0`. No incluye
  tráfico UDP.
- `supplementary_groups()` devuelve los SID de los grupos no deny-only del token
  del proceso.
- `thread_count()` devuelve el número de hilos de la instantánea Toolhelp.
- `namespaces()`, `socket_inodes()`, `limits()`, `capabilities()`,
  `seccomp_mode()`, `no_new_privs()`, `oom_score()`, `oom_score_adj()`,
  `cgroup_path()` y `cgroup()` devuelven `None`; son interfaces específicas de
  Linux/Android. `System::cgroup_details()` también devuelve `None`.

### Multihilo

`multithread` usa `rayon` en Windows, igual que en los backends Unix. Windows
paraleliza la creación inicial de procesos, la recolección de volúmenes/
particiones, las rutas y tablas de sockets, y las secciones independientes del
inventario hardware. Las cargas pequeñas se quedan en secuencial. Los
contadores GPU se añaden después de forma secuencial para no compartir una
única query PDH entre hilos.

### Limitaciones en VM

En una VM, SMBIOS puede omitir `board` o exponer nombres genéricos, ACPI puede
no exponer zona térmica, puede no haber batería, y la temperatura por núcleo/
potencia de paquete no están disponibles. PCI/USB, almacenamiento, módulos de
memoria, particiones, rutas, sockets y datos de procesos siguen funcionando
mientras el guest exponga los dispositivos/APIs correspondientes.

## Comportamiento específico de macOS

El backend de macOS vive en `src/platform/apple`; los bindings `unsafe` se
quedan bajo `src/platform/apple/ffi/` y `src/platform/apple/macos/ffi/`.

### Inventario hardware

`Hardware::new()` devuelve `Ok` en macOS y rellena las secciones disponibles
desde IOKit y el backend de componentes:

- `power_supplies` y `batteries`: fuentes de energía de IOKit.ps, clasificadas
  como batería, UPS, USB o red eléctrica. Los campos del diccionario que expone
  Apple se mapean a `present`, `status` de carga, `capacity` (porcentaje),
  `voltage` (µV), `current` (µA), `power_draw` (µW) derivado cuando ambos
  existen, `time_to_empty_seconds`/`time_to_full_seconds` (minutos convertidos
  a segundos), `health`, `serial` y `temperature_celsius`. Se añade una entrada
  `AC Power` de tipo `Mains` mientras macOS informa que la corriente alterna es
  la fuente suministrada. Los campos que IOKit.ps no expone (energía/carga,
  ciclos, fabricante, modelo, tecnología) quedan en `None`.
- `sensors`: sensores de temperatura del backend SMC/HID existente cuando la
  feature `component` está activa. `max` y `critical` se rellenan si están
  disponibles; `min`, `alarm` y tipos distintos de temperatura no existen.
- `bios`, `board`, `chassis`, `memory_devices`, `network_devices`,
  `pci_devices`, `usb_devices`, `displays` y `storage_devices` quedan vacíos o
  en `None`.

### Red

`NetworkData::carrier()` usa `IFF_RUNNING`; `rx_dropped()` mapea
`if_data64.ifi_iqdrops`, `tx_dropped()` mapea `ifmd_snd_drops`, y
`rx_multicast()`/`tx_multicast()`/`collisions()` mapean `ifi_imcasts`,
`ifi_omcasts` e `ifi_collisions`. `duplex()` y `carrier_changes()` quedan en
`None`, y los errores FIFO en `0`. `Networks::neighbors()` lee la tabla de
rutas con `NET_RT_FLAGS`/`RTF_LLINFO` y devuelve vecinos IPv4 e IPv6 con MAC,
nombre de interfaz, estado `Reachable`/`Incomplete` y el flag `RTF_ROUTER`.
Rutas, servidores DNS, conexiones de socket e información wireless quedan
vacíos/`None` en macOS.

### Procesos

Cuando no hay sandbox, `Process::tasks()` devuelve los IDs de hilo de 64 bits de
`PROC_PIDLISTTHREADS`. En macOS `Pid` se respalda con `u64` para que esos
identificadores quepan en `HashSet<Pid>`; los PIDs de proceso siguen siendo
valores pequeños. `Process::thread_count()` devuelve
`proc_taskinfo.pti_threadnum`. Las extensiones de proceso específicas de Linux
(`limits`, `capabilities`, `seccomp_mode`, `no_new_privs`, scores OOM,
`supplementary_groups`, `cgroup_path`, `cgroup`) y `System::cgroup_details()`
devuelven `None`.

### Sistema, CPU y virtualización

`System::cpu_details()` devuelve la lista de CPUs a partir de los datos básicos
más `vendor_id` y `model_name` desde sysctl; familia/modelo/stepping/microcódigo
se leen de `machdep.cpu.*` cuando el kernel los expone (Macs Intel). Flags,
topología, cachés y temperaturas por CPU quedan vacíos/`None`.
`System::virtualization()` consulta `sysctl kern.hv_vmm_present` y devuelve
`Virtual machine` cuando se ejecuta bajo un hipervisor; la detección de
contenedores no aplica y queda en `None`.

## Índice de métodos

| Tipo | Métodos |
|---|---|
| `System` | `new`, `new_all`, `new_with_specifics`, `refresh_specifics`, `refresh_all`, `refresh_memory`, `refresh_memory_specifics`, `refresh_cpu_usage`, `refresh_cpu_frequency`, `refresh_cpu_list`, `refresh_cpu_all`, `refresh_cpu_specifics`, `refresh_processes`, `refresh_processes_specifics`, `processes`, `process`, `processes_by_name`, `processes_by_exact_name`, `open_files_lists`, `process_network_usages`, `global_cpu_usage`, `cpus`, `total_memory`, `free_memory`, `available_memory`, `used_memory`, `total_swap`, `free_swap`, `used_swap`, `cgroup_limits`, `cgroup_details`, `memory_details`, `cpu_details`, `virtualization`, `uptime`, `boot_time`, `load_average`, `name`, `kernel_version`, `os_version`, `long_os_version`, `distribution_id`, `distribution_id_like`, `kernel_long_version`, `host_name`, `cpu_arch`, `physical_core_count`, `open_files_limit` |
| `Process` | `kill`, `kill_with`, `kill_and_wait`, `kill_with_and_wait`, `wait`, `name`, `cmd`, `exe`, `pid`, `cgroup_limits`, `environ`, `cwd`, `root`, `memory`, `virtual_memory`, `parent`, `status`, `start_time`, `run_time`, `cpu_usage`, `accumulated_cpu_time`, `disk_usage`, `user_id`, `effective_user_id`, `group_id`, `effective_group_id`, `session_id`, `tasks`, `thread_kind`, `exists`, `open_files`, `open_files_limit`, `gpu_usage`, `gpu_memory`, `open_files_list`, `priority`, `nice`, `affinity`, `io`, `namespaces`, `security_context`, `socket_inodes`, `network_usage`, `limits`, `capabilities`, `seccomp_mode`, `no_new_privs`, `oom_score`, `oom_score_adj`, `supplementary_groups`, `thread_count`, `cgroup_path`, `cgroup` |
| `Cpu` | `name`, `brand`, `vendor_id`, `frequency`, `usage` |
| `NetworkData` | `received`, `total_received`, `transmitted`, `total_transmitted`, `packets_received`, `total_packets_received`, `packets_transmitted`, `total_packets_transmitted`, `errors_on_received`, `total_errors_on_received`, `errors_on_transmitted`, `total_errors_on_transmitted`, `mac_address`, `ip_networks`, `mtu`, `transmit_link_speed`, `receive_link_speed`, `operational_state`, `duplex`, `carrier`, `carrier_changes`, `rx_dropped`, `tx_dropped`, `rx_multicast`, `tx_multicast`, `collisions`, `rx_fifo_errors`, `tx_fifo_errors`, `wireless` |
| `Disk` | `kind`, `id`, `name`, `file_system`, `mount_point`, `total_space`, `available_space`, `is_removable`, `is_read_only`, `usage`, `refresh`, `refresh_specifics`, `partitions`, `health`, `inodes`, `mount_options`, `io` |
| `Disks` | `new`, `new_with_refreshed_list`, `new_with_refreshed_list_specifics`, `refresh`, `refresh_specifics`, `partitions` |
| `Networks` | `new`, `new_with_refreshed_list`, `new_with_refreshed_addresses`, `refresh`, `routes`, `dns_servers`, `neighbors`, `connections` |
| `Component` / `Components` | `temperature`, `max`, `critical`, `label`, `id`, `refresh`; `Components::{new, new_with_refreshed_list, refresh, refresh_temperatures}` |
| `Gpu` / `Gpus` | `pci`, `vendor`, `model`, `usage`, `total_memory`, `used_memory`; `Gpus::{new, new_with_refreshed_list, new_with_refreshed_names, new_with_refreshed_list_without_vulkan, refresh}` |
| `User` / `Users` | `id`, `group_id`, `name`, `groups`; `Users::{new, new_with_refreshed_list, refresh, get_user_by_id}` |
| `Group` / `Groups` | `id`, `name`; `Groups::{new, new_with_refreshed_list, refresh}` |
| `Hardware` | `new`, `new_with_specifics`, `refresh` |

## Variantes de enums

| Enum | Variantes |
|---|---|
| `UpdateKind` | `Never`, `Always`, `OnlyIfNotSet` |
| `DiskKind` | `HDD`, `SSD`, `External`, `Network`, `DiskImage`, `Unknown(isize)` |
| `ProcessStatus` | `Idle`, `Run`, `Sleep`, `Stop`, `Zombie`, `Tracing`, `Dead`, `Wakekill`, `Waking`, `Parked`, `LockBlocked`, `UninterruptibleDiskSleep`, `Suspended`, `Unknown(u32)` |
| `ThreadKind` | `Kernel`, `Userland` |
| `KillError` | `SignalDoesNotExist`, `FailedToSendSignal` |
| `Signal` | `Hangup`, `Interrupt`, `Quit`, `Illegal`, `Trap`, `Abort`, `IOT`, `Bus`, `FloatingPointException`, `Kill`, `User1`, `Segv`, `User2`, `Pipe`, `Alarm`, `Term`, `Child`, `Continue`, `Stop`, `TSTP`, `TTIN`, `TTOU`, `Urgent`, `XCPU`, `XFSZ`, `VirtualAlarm`, `Profiling`, `Winch`, `IO`, `Poll`, `Power`, `Sys` |
| `InterfaceOperationalState` | `Up`, `Down`, `Testing`, `Unknown`, `Dormant`, `NotPresent`, `LowerLayerDown`, `Other` |
| `LinkDuplex` | `Full`, `Half` |
| `NeighborState` | `Incomplete`, `Reachable`, `Stale`, `Delay`, `Probe`, `Failed`, `NoArp`, `Permanent`, `Other(u16)` |
| `SensorKind` | `Temperature`, `Fan`, `Voltage`, `Current`, `Power`, `Humidity`, `Pwm`, `Energy`, `Other` |
| `PowerSupplyKind` | `Battery`, `Ups`, `Mains`, `Usb`, `Wireless`, `Unknown`, `Other(String)` |
| `NetworkBusType` | `Pci`, `Usb`, `Platform`, `Virtual`, `Other` |

## Índice de la API pública

| Módulo | Elementos públicos |
|---|---|
| `sinf::system` | `System`, `Process`, `Cpu`, `CpuCache`, `CpuCore`, `CpuDetails`, `CpuSocket`, `CpuState`, `HugePages`, `MemoryDetails`, `MemoryModule`, `MemoryPressure`, `NumaNode`, `Pressure`, `ZramDevice`, `Motherboard`, `Pid`, `get_current_pid`, `ProcessIo`, `ProcessNamespace`, `ProcessNetwork`, `ProcessLimit`, `ProcessLimits`, `ProcessCapabilities`, `CGroupDetails`, `CGroupMemory`, `CGroupCpu`, `CGroupPids`, `CGroupIo`, `VirtualizationInfo`, `Product`, `CpuRefreshKind`, `MemoryRefreshKind`, `ProcessRefreshKind`, `ProcessesToUpdate`, `RefreshKind`, `UpdateKind`, `CGroupLimits`, `KillError`, `LoadAvg`, `ProcessStatus`, `Signal`, `ThreadKind`, `MINIMUM_CPU_UPDATE_INTERVAL`, `SUPPORTED_SIGNALS` |
| `sinf::disk` | `Disk`, `Disks`, `DiskKind`, `DiskRefreshKind`, `Partition`, `DiskHealth`, `DiskIo`, `InodeUsage` |
| `sinf::component` | `Component`, `Components` |
| `sinf::gpu` | `Gpu`, `Gpus`, `PCI` |
| `sinf::network` | `Networks`, `NetworkData`, `MacAddr`, `MacAddrFromStrError`, `IpNetwork`, `IpNetworkFromStrError`, `InterfaceOperationalState`, `LinkDuplex`, `Route`, `Neighbor`, `NeighborState`, `Connection`, `WirelessInfo` |
| `sinf::user` | `User`, `Users`, `Group`, `Groups` |
| `sinf::hardware` | `Hardware`, `HardwareRefreshKind`, `Bios`, `Board`, `Chassis`, `MemoryDevice`, `NetworkDevice`, `NetworkBusType`, `UsbNetworkInfo`, `PciDevice`, `UsbDevice`, `Battery`, `PowerSupply`, `PowerSupplyKind`, `Sensor`, `SensorKind`, `Display`, `StorageDevice` |
| `sinf::common` | `DiskUsage`, `Uid`, `Gid`, y `Sid` en Windows |
| `sinf::prelude` | Re-exports de conveniencia de tipos comunes |
| `sinf::Error` | `Unsupported`, `Io`, `Other` |

## Ver también

- [Referencia de la API](api.md)
- [Features y plataformas](features.md)
- [Modelo de refresco](refresh.md)
- [Soporte de serde](serde.md)
- [Señales](signals.md)
- [IDs de proceso](pid.md)
- [IDs de vendor PCI](reference/pci-vendor-ids.md)
- Snippets por dominio: [sistema](snippets/system.md),
  [procesos](snippets/process.md), [CPU](snippets/cpu.md),
  [discos](snippets/disk.md), [red](snippets/network.md),
  [usuarios](snippets/user.md), [componentes](snippets/component.md),
  [GPUs](snippets/gpu.md), [hardware](snippets/hardware.md),
  [refresh kinds](snippets/refresh.md)
