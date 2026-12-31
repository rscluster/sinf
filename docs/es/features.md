# Features y plataformas

## Features de Cargo

| Feature | Por defecto | Propósito |
|---|---|---|
| `hardware` | sí | Inventario hardware: firmware, ranuras de memoria SMBIOS, PCI/PCIe, USB, suministros de energía, sensores, pantallas y almacenamiento. |
| `component` | sí | Componentes de hardware y sensores. |
| `disk` | sí | Discos y uso de disco. |
| `gpu` | sí | Información de GPU. |
| `network` | sí | Interfaces de red, tráfico, detalles de enlace y vecinos. |
| `system` | sí | Sistema, CPU, memoria, procesos, cgroups y virtualización. |
| `user` | sí | Usuarios y grupos. |
| `serde` | no | `Serialize`/`Deserialize` para tipos públicos. |
| `multithread` | no | Refresco y recolección de detalles en paralelo con `rayon`. |
| `apple-sandbox` | no | Evita APIs restringidas por Apple. |
| `linux-tmpfs` | no | Incluye puntos de montaje tmpfs en la lista de discos. |
| `debug` | no | Salida de depuración (`sinf_debug!`). |
| `fuzzing` | no | Helpers ocultos para el harness `fuzz/`; no es API pública. |

Ejemplo:

```bash
cargo build --no-default-features --features system,disk
```

## Plataformas soportadas

| Plataforma | Backend |
|---|---|
| Linux / Android / Raspberry Pi | `src/platform/linux` |
| macOS / iOS | `src/platform/apple` (shared) |
| FreeBSD | `src/platform/freebsd` |
| NetBSD | `src/platform/netbsd` |
| FreeBSD + NetBSD helpers | `src/platform/bsd` |
| Windows | `src/platform/windows` |

El inventario hardware está implementado en Linux/Android, Windows y
parcialmente en macOS (IOKit.ps y SMC/HID); iOS, FreeBSD y NetBSD devuelven
`Error::Unsupported`.

Los objetivos no soportados se rechazan en tiempo de compilación con un error claro.

## Notas por plataforma

- **Instantáneas selectivas**: `Hardware::new_with_specifics(HardwareRefreshKind)` carga solo las secciones de inventario seleccionadas; `Networks::new_with_refreshed_addresses()` devuelve nombres de interfaz, MACs y redes IP; `Gpus::new_with_refreshed_names()` devuelve nombres de vendor/modelo; `Gpus::new_with_refreshed_list_without_vulkan()` añade datos sysfs de AMD y NVML de NVIDIA sin cargar Vulkan. `Components::refresh_temperatures()` actualiza temperaturas sin reescanear sysfs y `System::process_network_usages(&pids)` agrupa consultas TCP. Linux y Android usan las rutas optimizadas, macOS respeta los loaders selectivos de hardware y otros backends caen a los constructores completos.
- **Contenedores Linux y WSL** pueden no exponer los dispositivos
  `hwmon`/`thermal` del host; los componentes pueden quedar vacíos o no
  coincidir con el host.
- **Sandbox de Apple**: usa `apple-sandbox` para evitar APIs restringidas en
  builds de App Store. En macOS desactiva la enumeración de procesos, las
  señales y los sensores de componentes; memoria, CPU, red y suministros de
  energía vía IOKit.ps siguen disponibles.
- **Multithread en Apple**: en macOS, `multithread` usa `rayon` para el refresco
  de procesos; `apple-sandbox` lo mantiene secuencial. Los montajes de red se
  filtran con `MNT_LOCAL` antes de cualquier consulta de propiedades
  CoreFoundation.
- **Raspberry Pi**: la compilación cruzada suele ser más rápida que compilar en
  el dispositivo. Ver [CONTRIBUTING.md](../../CONTRIBUTING.md#cross-compilation-raspberry-pi-example).
- **Inventario hardware** está implementado por el backend Linux en Linux y
  Android (con cobertura parcial en Android), por el backend Windows (SMBIOS,
  SetupAPI y Win32) y parcialmente en macOS (suministros/baterías vía IOKit.ps y
  sensores de temperatura SMC/HID cuando `component` está activo). Windows deja
  vacías las secciones de firmware que el hipervisor omite; macOS deja vacías
  firmware, PCI, USB, pantallas y almacenamiento. iOS, FreeBSD y NetBSD
  devuelven `Error::Unsupported`.
- **Detalles extendidos de sistema, discos, red y procesos** están
  implementados en Linux y Android. Incluyen zram, NUMA, PSI, identidad y
  topología de CPU, particiones, salud/SMART de disco, suministros de energía
  (baterías, UPS, red eléctrica, USB e inalámbricos), sensores hwmon con
  umbrales, humedad, energía y PWM de solo lectura, detalles de enlace de red y
  vecinos ARP/NDP, rutas, DNS, sockets, wireless, límites/capabilities/seccomp/
  OOM/grupos suplementarios/número de hilos/ruta de cgroup de procesos,
  información detallada de cgroup v2 (v1 best effort), ranuras de memoria
  SMBIOS, velocidad/ancho de enlace PCIe, nodo NUMA, grupo IOMMU, detección de
  virtualización y contenedores, namespaces y etiquetas de seguridad. Los campos
  SMART nativos normalmente requieren root o acceso equivalente al dispositivo
  crudo. Windows implementa un subconjunto nativo: caché de memoria,
  flags/topología/cachés/frecuencia de CPU, identidad de CPU y microcódigo,
  detección de virtualización, gobernador y frecuencia mínima desde el plan de
  energía, particiones, salud/SMART, opciones de montaje, contadores de I/O,
  rutas, DNS, sockets TCP/UDP, wireless (WLAN), vecinos ARP/NDP,
  carrier/descartes de enlace, ranuras de memoria SMBIOS (incluidas vacías),
  propiedades de enlace PCIe y nodo NUMA, prioridad/nice/afinidad/I/O/lista y
  lote de ficheros abiertos de procesos, rutas/DNS cacheados, enumeración de
  GPUs solo por nombres mediante DXGI, nivel de integridad del token, SID de
  grupos del token, número de hilos y estadísticas extendidas TCP, además de
  detalles de suministro de batería y puntos de disparo térmico ACPI. macOS
  implementa suministros/baterías, sensores de temperatura, detalles de enlace de red
  (`carrier`, descartes, multicast, colisiones), vecinos ARP/NDP,
  `tasks()`/`thread_count()` con IDs de 64 bits, identidad de CPU (`vendor_id`,
  `model_name` y en Macs Intel familia/modelo/stepping/microcódigo) y detección
  de hipervisor. Los campos no soportados devuelven valores básicos, colecciones
  vacías o `None`. iOS, FreeBSD y NetBSD usan el fallback básico.
- **El uso de red por proceso** es solo TCP. Linux/Android leen `TCP_INFO`;
  Windows usa estadísticas extendidas TCP, donde la recolección de bytes
  normalmente requiere privilegios de administrador. No incluye tráfico UDP ni
  de sockets Unix.
- **Notas de rendimiento específicas de Windows:** el uso de CPU usa deltas de
  `NtQuerySystemInformation(SystemProcessorPerformanceInformation)` en lugar de
  PDH; `Gpus::new()` y `Gpus::new_with_refreshed_names()` no crean la consulta
  PDH de GPU Engine (se crea de forma perezosa en el primer `refresh()`
  completo); `System::open_files_lists(&pids)` lee la tabla de handles una vez
  para varios procesos; `Process::thread_count()` es barato mientras
  `Process::tasks()` recorre la lista de hilos del sistema por PID;
  `Networks::routes_cached()` y `dns_servers_cached()` cachean hasta el
  siguiente refresco; `Components::refresh()` y `System::cpu_details()`
  incluyen consultas WMI/plan de energía de unos milisegundos, así que allí es
  razonable una cadencia más lenta. `Process::status()` informa `Run` y
  `start_time()` es `0` para procesos que no se pueden abrir.
