# Referencia de la API

`sinf` expone un módulo público por dominio. Cada módulo se activa con su
feature de Cargo y puede usarse de forma independiente. El rustdoc es la
referencia de métodos; esta página resume la superficie pública y los patrones
comunes.

## Módulos

| Módulo | Feature | Tipos principales |
|---|---|---|
| `sinf::hardware` | `hardware` | `Hardware`, `HardwareRefreshKind`, `Bios`, `Board`, `Chassis`, `MemoryDevice`, `NetworkDevice`, `NetworkBusType`, `UsbNetworkInfo`, `PciDevice`, `UsbDevice`, `Battery`, `PowerSupply`, `PowerSupplyKind`, `Sensor`, `SensorKind`, `Display`, `StorageDevice` |
| `sinf::system` | `system` | `System`, `Process`, `Cpu`, `CpuCache`, `CpuCore`, `CpuDetails`, `CpuSocket`, `CpuState`, `HugePages`, `MemoryDetails`, `MemoryModule`, `MemoryPressure`, `NumaNode`, `Pressure`, `ZramDevice`, `Motherboard`, `Product`, `Pid`, `RefreshKind`, `CpuRefreshKind`, `MemoryRefreshKind`, `ProcessRefreshKind`, `ProcessesToUpdate`, `UpdateKind`, `ProcessStatus`, `Signal`, `LoadAvg`, `CGroupLimits`, `CGroupDetails`, `CGroupMemory`, `CGroupCpu`, `CGroupPids`, `CGroupIo`, `ProcessLimit`, `ProcessLimits`, `ProcessCapabilities`, `VirtualizationInfo`, `KillError`, `ThreadKind`, `ProcessIo`, `ProcessNamespace`, `ProcessNetwork` |
| `sinf::disk` | `disk` | `Disk`, `Disks`, `DiskKind`, `DiskRefreshKind`, `Partition`, `DiskHealth`, `DiskIo`, `InodeUsage` |
| `sinf::component` | `component` | `Component`, `Components` |
| `sinf::gpu` | `gpu` | `Gpu`, `Gpus`, `PCI` |
| `sinf::network` | `network` | `Networks`, `NetworkData`, `MacAddr`, `IpNetwork`, `InterfaceOperationalState`, `LinkDuplex`, `Neighbor`, `NeighborState`, `Route`, `Connection`, `WirelessInfo` |
| `sinf::user` | `user` | `User`, `Users`, `Group`, `Groups` |
| `sinf::common` | compartido | `DiskUsage`, `Uid`, `Gid` |
| `sinf::prelude` | compartido | Re-exports de conveniencia |
| `sinf::Error` | compartido | Tipo de error |


## Ubicación del código

| Módulo público | Código |
|---|---|
| `sinf::system` | `src/system/` |
| `sinf::disk` | `src/disk/` |
| `sinf::component` | `src/component/` |
| `sinf::gpu` | `src/gpu/` |
| `sinf::network` | `src/network/` |
| `sinf::user` | `src/user/` |
| `sinf::hardware` | `src/hardware/` |
| `sinf::common` | `src/common/` |
| `sinf::prelude` | `src/prelude.rs` |
| `sinf::fuzzing` | oculto para `fuzz/` |

Los módulos públicos se conectan en `src/lib.rs`. Usan
`#![forbid(unsafe_code)]`; el acceso al SO está detrás de la frontera segura
descrita en [convenciones estructurales](structure.md#frontera-de-seguridad-ffi).

## Errores

Los constructores que pueden fallar devuelven `Result<T, sinf::Error>`. Los
métodos de refresco devuelven `()` o un contador, según se documenta en cada
método; si un refresco falla, se conserva el snapshot anterior sin hacer panic.

- `Error::Unsupported`: el objetivo o la feature no puede dar la información.
- `Error::Io`: error de E/S leyendo la fuente subyacente.
- `Error::Other`: cualquier otro error del backend.

## Inventario hardware

`Hardware::new()` devuelve un snapshot con firmware (BIOS/placa/chasis y
módulos de memoria SMBIOS, incluidas ranuras vacías mediante
`MemoryDevice::is_populated`), dispositivos PCI (velocidad/ancho de enlace,
nodo NUMA y grupo IOMMU en Linux/Android), dispositivos USB, baterías, todos los
suministros de energía (`PowerSupply`/`PowerSupplyKind`), sensores
(`Sensor`/`SensorKind` con `min`/`max`/`critical`/`alarm`, humedad, energía y
PWM de solo lectura cuando se expone), pantallas y dispositivos de
almacenamiento. `Hardware::refresh()` lo recarga.
`Hardware::new_with_specifics(HardwareRefreshKind)` carga solo las secciones
seleccionadas: parte de `HardwareRefreshKind::nothing()` o `everything()` y usa
`with_firmware`, `with_memory_devices`, `with_network_devices`,
`with_pci_devices`, `with_usb_devices`, `with_power_supplies`, `with_sensors`,
`with_displays` y `with_storage_devices` (cada uno con su `without_*` y getter).
Linux, Android y macOS ejecutan solo los loaders seleccionados; Windows y los
backends stub delegan en el `Hardware::new()` completo. Los dispositivos de red
incluyen `bus_type`, `is_wireless` y, para interfaces USB, el `UsbNetworkInfo`
correlacionado (vendor/product/serial) sin añadir a la lista dispositivos USB
que no sean de red.

El inventario está implementado por el backend Linux en Linux y Android mediante
sysfs/procfs, por el backend Windows mediante SMBIOS, SetupAPI y Win32
(incluidas baterías de clase batería, puntos de disparo térmico ACPI,
propiedades de enlace PCIe y nodo NUMA) y parcialmente por el backend de macOS
mediante IOKit.ps (suministros y baterías) y el backend de componentes SMC/HID
(sensores de temperatura). En Android la cobertura es parcial porque muchas
fuentes DMI, EDID y hwmon no existen. Windows deja vacías las secciones de
firmware que el hipervisor omite (por ejemplo, `board` si falta SMBIOS tipo 2);
macOS deja vacías firmware, PCI, USB, pantallas y almacenamiento. iOS, FreeBSD y
NetBSD devuelven `Error::Unsupported`. Si faltan permisos o drivers, los campos
o listas quedan vacíos, no falla la llamada completa.

## System

`System` contiene el estado refrescable. Mantén una instancia viva en lugar de
recrearla:

```rust
use sinf::system::{RefreshKind, System};

let mut sys = System::new_with_specifics(RefreshKind::everything())?;
sys.refresh_all();
```

Grupos de métodos:

- Construcción: `new`, `new_all`, `new_with_specifics`.
- Refresco: `refresh_all`, `refresh_specifics`, `refresh_memory_specifics`,
  `refresh_cpu_*`, `refresh_processes*`.
- Procesos: `processes`, `process`, `processes_by_name`,
  `processes_by_exact_name`, `open_files_lists`, `process_network_usages`.
- CPU: `cpus`, `global_cpu_usage`.
- Memoria: `total_memory`, `free_memory`, `available_memory`, `used_memory`,
  `total_swap`, `free_swap`, `used_swap`, `cgroup_limits`, `cgroup_details`.
- Información estática: `name`, `kernel_version`, `os_version`,
  `long_os_version`, `distribution_id`, `distribution_id_like`,
  `kernel_long_version`, `host_name`, `cpu_arch`, `uptime`, `boot_time`,
  `load_average`, `physical_core_count`, `open_files_limit`, `virtualization`.

`Process` expone identidad, línea de comandos, ejecutable, cwd, root, entorno,
memoria, CPU, uso de disco, estado, UIDs/GIDs, tareas y operaciones de señal.
Las tareas (hilos) se excluyen por defecto; actívalas con
`ProcessRefreshKind::with_tasks()`.
`Cpu` expone nombre, marca, vendor, frecuencia y uso.

En Linux y Android, `Process` también expone `open_files_list`, `priority`,
`nice`, `affinity`, `io`, `namespaces`, `security_context`, `socket_inodes`,
`network_usage`, `limits`, `capabilities`, `seccomp_mode`, `no_new_privs`,
`oom_score`, `oom_score_adj`, `supplementary_groups`, `thread_count`,
`cgroup_path` y `cgroup`. Windows implementa `open_files_list` (enumeración de
handles; cada llamada recorre la tabla de handles del sistema, así que para
varios procesos usa el lote `System::open_files_lists(&pids)`), `priority`, un
`nice` aproximado, `affinity`, `io`, `security_context` (nivel de integridad
del token), `network_usage`, `supplementary_groups` (SID de grupos del token) y
`thread_count` (Toolhelp); `namespaces`, `socket_inodes`, los límites/seguridad
y los métodos de cgroup devuelven `None`. En Windows `tasks()` recorre la lista
de hilos del sistema por PID (`thread_count()` es barato), `status()` informa
`Run` para todos los procesos y `start_time()` es `0` cuando no se puede abrir
el proceso. `System::open_files_lists(&pids)` devuelve los archivos abiertos de
varios procesos desde una única instantánea de la tabla de handles en Windows
(omite los procesos que no puede abrir) y delega en `Process::open_files_list`
por PID en Linux y Android. macOS implementa `thread_count` desde
`proc_taskinfo.pti_threadnum`; el resto de extensiones de proceso devuelven
`None`. `network_usage` es solo TCP: Linux/Android leen `TCP_INFO`; Windows usa
estadísticas extendidas TCP, donde activar la recolección de bytes normalmente
requiere privilegios de administrador (`tcp_sockets` sí se rellena). No incluye
tráfico UDP ni de sockets Unix. `tasks` está disponible en Linux, Android,
Windows, macOS, FreeBSD y NetBSD; en macOS las tareas son los IDs de hilo de
64 bits de `PROC_PIDLISTTHREADS` (`Pid` es `u64` en ese objetivo). `thread_kind`
solo tiene sentido en Linux y Android, donde las tareas se exponen como procesos
de hilo.

Los refresh kinds seleccionan qué se refresca. Empieza en `nothing` y añade lo
necesario; `everything` refresca todo lo soportado.

### Memoria extendida

`System::memory_details()` devuelve un snapshot `MemoryDetails` con buffers,
page cache, memoria compartida, slab reclamable, huge pages, pressure stall
information, nodos NUMA, dispositivos zram y módulos de memoria EDAC.

Se lee de `/proc` y `/sys` en Linux y Android. Windows rellena los totales
básicos y `cached` desde `PERFORMANCE_INFORMATION`; el resto de campos extendidos
queda a cero o vacío. Otras plataformas devuelven los totales básicos y las
colecciones extendidas vacías.

### CPU extendida

`System::cpu_details()` devuelve `CpuDetails` con flags, topología de
socket/núcleo, niveles de caché, gobernadores y rangos de frecuencia por CPU,
temperatura y potencia del paquete.

Se lee de `/proc/cpuinfo` y `/sys` en Linux y Android. Las temperaturas por
CPU se mapean desde las etiquetas de `coretemp`/PECI cuando el driver las
expone; la potencia de paquete usa RAPL o hwmon. En Windows el uso de CPU se
muestrea con deltas por procesador de
`NtQuerySystemInformation(SystemProcessorPerformanceInformation)` (el primer
refresco de uso registra la línea base), sin crear ninguna consulta PDH;
`cpu_details()` ejecuta las consultas de esquema de energía/frecuencia y, con
la feature `component`, la sonda WMI de la zona térmica (~10 ms por llamada).
Windows lee CPUID,
`GetLogicalProcessorInformationEx` y `CallNtPowerInformation`,
vendor/modelo/familia/stepping y microcódigo de CPU, y opcionalmente la
temperatura de la zona térmica ACPI; la temperatura por CPU y la potencia quedan
en `None`. macOS rellena `vendor_id`/`model_name` desde sysctl y familia/modelo/
stepping/microcódigo cuando se expone (Macs Intel); flags, topología, cachés y
temperaturas quedan vacíos/`None`. Otras plataformas devuelven la lista de CPUs
construida con los datos básicos y el resto de campos extendidos vacíos.

### Cgroups y virtualización

`System::cgroup_details()` y `Process::cgroup()` devuelven `CGroupDetails` con
la versión de jerarquía, ruta, controladores, `CGroupMemory`, `CGroupCpu`,
`CGroupPids`, `CGroupIo` y `MemoryPressure`. Cgroup v2 está totalmente soportado
en Linux/Android; v1 es best effort para memoria, CPU y pids. Los campos no
disponibles o ilimitados son `None`; otras plataformas devuelven `None`.

`System::virtualization()` devuelve `VirtualizationInfo` con `hypervisor` y
`container` opcionales. La detección es best-effort en Linux/Android mediante
cadenas DMI, archivos marcadores y rutas de cgroup, y en Windows mediante
cadenas de firmware/registro, CPUID y variables de entorno; macOS consulta
`sysctl kern.hv_vmm_present`. No se ejecutan comandos externos ni se consultan
daemons o sockets. Otras plataformas devuelven campos `None`.

## Colecciones

`Disks`, `Components`, `Gpus`, `Users`, `Groups` y `Networks` siguen el mismo
patrón:

- `new()` crea una colección vacía.
- `new_with_refreshed_list()` la crea y refresca.
- `Networks::new_with_refreshed_addresses()` y `Gpus::new_with_refreshed_names()` crean instantáneas solo de direcciones y solo de nombres (véase cada sección).
- `Gpus::new_with_refreshed_list_without_vulkan()` crea una lista de GPUs Linux/Android sin Vulkan (nombres + sysfs AMD/NVML NVIDIA si están disponibles).
- `Components::refresh_temperatures()` refresca temperaturas de componentes ya listados sin reescanear sysfs.
- `refresh(...)` la actualiza.
- Implementan `Deref` a slice (o mapa para `Networks`) e `IntoIterator` para
  `&` y `&mut` cuando aplica.
- `From<Collection> for Vec<T>` está disponible en la mayoría.

```rust
use sinf::disk::Disks;

let disks = Disks::new_with_refreshed_list()?;
for disk in &disks {
    println!("{:?}", disk.name());
}
```

## Discos

`Disk` expone `kind`, `id`, `name`, `file_system`, `mount_point`,
`total_space`, `available_space`, `is_removable`, `is_read_only`, `usage`,
`refresh` y `refresh_specifics`.

`DiskRefreshKind` selecciona `kind`, `storage`, `io_usage` y `network`, además
de `fast_storage` (consulta rápida de `storage` opcional solo en macOS; se ignora
en el resto y está desactivada en `default()`/`everything()`). Los montajes de red
se excluyen por defecto; activar `network` puede colgar en Linux con montajes
CIFS/NFS hard.

En Linux, Android y Windows, `Disk::partitions`, `Disk::health`,
`Disk::mount_options` y `Disk::io` añaden listas de particiones, salud e
identidad, opciones de montaje y contadores de I/O del dispositivo de bloque.
`Disks::partitions()` devuelve todas las particiones. `Disk::health` combina
sysfs con lectura SMART nativa (NVMe Get Log Page o ATA SMART READ DATA) cuando
los permisos lo permiten; Windows usa `IOCTL_STORAGE_QUERY_PROPERTY`, SMART ATA
o el log de salud NVMe. Las lecturas SMART normalmente requieren root o acceso
equivalente al dispositivo crudo; sin ello solo se rellenan los campos derivados
de sysfs. `Disk::inodes` sigue siendo solo Linux/Android. En otras plataformas
devuelven valores vacíos o `None`.

## Red

`Networks` es un mapa de nombre de interfaz (`OsString`) a `NetworkData`.
`NetworkData` expone contadores de bytes/paquetes/errores, `mac_address`,
`ip_networks`, `mtu`, `transmit_link_speed`, `receive_link_speed` y
`operational_state`. Los contadores delta (`received`, `transmitted`, ...)
requieren dos refrescos; los totales (`total_received`, ...) son acumulados. `Networks::new_with_refreshed_addresses()` devuelve nombres de interfaz,
MACs y redes IP sin contadores de enlace ni detalles wireless; en Linux y
Android usa una sola pasada `getifaddrs` y el resto de plataformas cae a
`new_with_refreshed_list()`.

`MacAddr` e `IpNetwork` implementan `FromStr` y `Display`.
`InterfaceOperationalState` refleja los estados de interfaz de RFC 2863;
`LinkDuplex` informa `Full` o `Half` cuando la plataforma expone el modo dúplex.

En Linux, Android y Windows, `Networks::routes`, `Networks::dns_servers`,
`Networks::connections` y `Networks::neighbors` exponen rutas IPv4/IPv6,
servidores DNS, sockets TCP/UDP abiertos y vecinos ARP/NDP (Linux/Android
también listan sockets Unix). macOS implementa `Networks::neighbors` mediante
mensajes de ruta `NET_RT_FLAGS`/`RTF_LLINFO` (las entradas resueltas se mapean a
`Reachable`, las que no tienen MAC a `Incomplete`, y el flag de router sale de
`RTF_ROUTER`). `NetworkData` también expone `duplex`, `carrier`,
`carrier_changes` y contadores de descartes/multicast/colisiones/FIFO; Windows
rellena `carrier` y los descartes desde `MIB_IF_ROW2` y deja el resto en
`None`/`0`; macOS rellena `carrier` desde `IFF_RUNNING` y descartes/multicast/
colisiones desde `if_data64`, dejando `duplex`/`carrier_changes` en `None` y
errores FIFO en `0`. `NetworkData::wireless` devuelve SSID, señal, calidad y
frecuencia mediante nl80211/wireless extensions en Linux/Android y la API WLAN
en Windows. Windows no expone inodos de socket ni UIDs numéricos, así que
`inode` es `0` y `uid` es `None`. Otras plataformas devuelven colecciones vacías
o `None`. `Networks::routes_cached()` y `Networks::dns_servers_cached()` cachean
el primer resultado tras cada `refresh()`: en Windows evitan repetir las
consultas de rutas y DNS (`dns_servers()` cuesta unos milisegundos por llamada
allí); en el resto de plataformas se comportan como `routes()` y
`dns_servers()`.

## Usuarios y grupos

`Users` y `Groups` listan la base local de usuarios/grupos. `User` y `Group`
exponen `id` y `name`; `User` también `group_id` (un `Option`, ya que el grupo
primario puede no estar disponible) y `groups()`.
`Users::get_user_by_id` resuelve un UID de proceso cuando la base está cargada.
`Uid` y `Gid` viven en `sinf::common` e implementan `Deref`, `FromStr` y
`TryFrom<usize>` cuando la plataforma lo permite. En Windows ambos envuelven un
security identifier (SID); `Group::id` es el SID del grupo y `User::group_id`
devuelve `Some(SID)` cuando se puede resolver el grupo primario.

## Componentes y GPUs

`Component` expone `temperature`, `max`, `critical`, `label`, `id` y
`refresh`. Los valores pueden ser `None` si la plataforma o el driver no
exponen el sensor.

`Gpu` expone `pci`, `vendor`, `model`, `usage`, `total_memory` y
`used_memory`. `Gpus::new_with_refreshed_list_without_vulkan()` es un constructor aditivo de Linux/Android que mantiene nombres más datos sysfs de AMD y NVML de NVIDIA sin cargar nunca Vulkan; las GPUs que lo necesiten conservan el nombre con uso/memoria `None`, y su `refresh()` sigue en modo sin Vulkan. El resto de backends cae a `new_with_refreshed_list()`.
`Gpus::new_with_refreshed_names()` rellena solo los nombres de
vendor y modelo (uso y memoria quedan en `None`); en Linux y Android resuelve
dispositivos PCI de clase display y nombres de `pci.ids` sin inicializar
NVML/Vulkan, en Windows lista adaptadores DXGI sin crear la consulta PDH de GPU
Engine (se crea de forma perezosa en el primer refresco completo; `Gpus::new()`
tampoco la crea), y otras plataformas caen a `new_with_refreshed_list()`. En
Windows el refresco de `Component`/`Components` vuelve a sondear la zona
térmica ACPI por WMI en cada llamada (incluso con la lista vacía), así que allí
es razonable una cadencia de refresco más lenta.
El soporte depende de la plataforma y los drivers; las GPUs
Apple M-series usan una dirección PCI sintética. Los nombres de vendor salen de
la [tabla de IDs PCI](reference/pci-vendor-ids.md).

## serde

Con la feature `serde`, los snapshots en vivo implementan `Serialize` y los
tipos de valor implementan `Serialize` y `Deserialize`. Consulta
[soporte de serde](serde.md) para los nombres estables, la representación de
identificadores y las notas de privacidad.

## Hilos

Los snapshots son `Send` y `Sync` en las plataformas soportadas, pero el estado
opaco de plataforma puede imponer restricciones adicionales. La feature
`multithread` activa refrescos paralelos con `rayon` en todos los backends,
incluido Windows. Si no se activa, los refrescos son secuenciales. La
feature también paraleliza la recolección extendida de CPU, red, inventario
hardware y particiones cuando el backend expone trabajo independiente y el
volumen es suficiente; los colectores pequeños siguen siendo secuenciales para
evitar el coste de hilos.
El uso de CPU y procesos requiere al menos `MINIMUM_CPU_UPDATE_INTERVAL` entre
lecturas; Linux/Android/macOS pueden sobrescribir ese mínimo para CPU con
`CpuRefreshKind::with_min_interval(Duration)` (por defecto no cambia).

## Soporte de plataformas

| Plataforma | Backend |
|---|---|
| Linux / Android / Raspberry Pi | `platform/linux` |
| FreeBSD | `platform/freebsd` |
| NetBSD | `platform/netbsd` |
| macOS / iOS | `platform/apple` |
| Windows | `platform/windows` |


Ver [features.md](features.md) para la matriz de features y
[structure.md](structure.md) para la organización del código.
