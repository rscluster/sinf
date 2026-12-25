# Arquitectura

## Capas

| Capa | Ubicación | Responsabilidad |
|---|---|---|
| API pública | `src/system/`, `src/disk/`, `src/component/`, `src/gpu/`, `src/network/`, `src/user/`, `src/hardware/` | Módulos de dominio tras feature flags. Cada uno expone sus tipos (`sinf::system::System`, `sinf::disk::Disks`, `sinf::hardware::Hardware`, ...). |
| Tipos compartidos | `src/common/` | Tipos usados por más de un dominio (`DiskUsage`, `Uid`, `Gid`). |
| Backends de plataforma | `src/platform/` | Implementación y despacho por SO (`linux`/Android, `apple` para macOS/iOS, `freebsd`, `netbsd`, `windows`). |
| Soporte compartido | `src/platform/unix/`, `src/platform/apple/`, `src/platform/bsd/` | Código compartido entre backends (helpers libc, usuarios/grupos, internals Apple, helpers sysctl BSD). |
| Soporte | `src/support/` (`macros`, `error`, `debug`, `utils`, `serde`, `impl_get_set`) | Utilidades transversales. |

Cada carpeta de dominio es independiente: al desactivar su feature de Cargo se
elimina el módulo completo, así que un fallo en un dominio no afecta a los demás.

## Flujo de módulos

```text
src/lib.rs
  ├── pub mod system;        // feature = "system"
  ├── pub mod disk;          // feature = "disk"
  ├── pub mod hardware;      // feature = "hardware"
  ├── pub mod component;     // feature = "component"
  ├── pub mod gpu;           // feature = "gpu"
  ├── pub mod network;       // feature = "network"
  ├── pub mod user;          // feature = "user"
  ├── pub mod common;        // tipos compartidos
  ├── pub mod prelude;       // re-exports de conveniencia
  └── mod platform;          // cfg_select! elige un backend como `crate::sys`
        ├── linux/
        ├── freebsd/
        ├── netbsd/
        ├── windows/
        ├── apple/           // macOS + iOS
        ├── bsd/             // helpers compartidos FreeBSD/NetBSD
        └── unix/            // helpers compartidos Unix
```

`src/platform/mod.rs` expone el backend elegido como `crate::platform::sys`.

La raíz de `src/` solo contiene `lib.rs` y `prelude.rs`; el resto son carpetas de dominio, plataforma o soporte.
Los módulos públicos de dominio llaman a `sys` y se mantienen independientes del SO.

Los backends grandes están divididos por responsabilidad:

- `linux/process/`: `inner`, `refresh`, `details`, `extra`, `network`, helpers de parseo, escaneo fdinfo `gpu`, `status`, `tests`.
- `linux/system/`: `inner` (refresh), `info` (`/proc`, os-release), `cpu_details/{mod,identity,parallel,sensors,topology}`, `memory_details/{mod,edac,numa,pressure,zram}`, `virtualization`, `tests`.
- `linux/cgroup/`: `details`, `limits`, `parse`, `types`, `tests`.
- `linux/cpu/`: parseo de `cpuinfo`, tablas ARM, `tests`.
- `linux/motherboard/`: lectores `dmi` y `device_tree`.
- `linux/network/`: `details`, `nl80211`, `state`, `sysfs`, `wireless`, `neighbors`, `tests`.
- `linux/utils/`: helpers `fs` y `parse`.
- `gpu/`: `device`, `gpus`, `pci` y `vendor/` (lookup + `ids/` por rangos).
- `linux/gpu/`: helpers `sysfs`, `nvidia`, `vulkan`.
- `linux/hardware/`: `dmi`, `pci`, `usb`, `battery`, `sensor`, `display`, `storage`.
- `linux/component/`: `helpers` (parseo hwmon), `tests`.
- `linux/disk/`: `helpers` (parseo de dispositivo/montaje), `stats` (/proc/diskstats), `tests`.
- `apple/`: `cpu/{brand,frequency,usage}`, `disk/{inner,list,new,tests}`,
  `gpu/{info,inner,pci}`, `process/{inner,status}`,
  `system/{cpu,cpu_details,memory,process,info_methods,virtualization}`,
  `ffi/{disk,gpu,io_kit,mach,network,objc,power,process,system,users}` y
  `sandbox/` para stubs restringidos. Las claves de volúmenes y los
  diccionarios de propiedades se exponen con `VolumeKey`/`VolumeProperties`
  en `ffi/disk.rs`.
- `apple/macos/`: `component/{arm/{client,sensor},x86/{io_service,smc}}`,
  `ffi/{cpu,disk,hid,smc,system}`, `hardware/{mod,power}`,
  `network.rs` (detalles de enlace y vecinos) y
  `process/{accessors,cpu,info,list,lifecycle,tasks,update}`.
- `bsd/`: `sysctl`, `network/{data,state}`, `component` compartido, `gpu`,
  `system_common` y el núcleo compartido `network_data`.
- `freebsd/disk/`, `netbsd/disk/`: `inner`, `io`, `list`, `values`
  (y `geom` en FreeBSD).
- `freebsd/utils/`, `netbsd/utils/`: `sysctl`, `strings` y helpers propios
  `kenv` o `process`.
- `linux/`: `cpu/{wrapper,values,inner,frequency,topology}`,
  `system/{cpu,memory,process,state,info,info_methods}`.
- `windows/`: `cpu/{mod,topology}`, `disk/{details,enumerate,inner}`,
  `ffi/{disk_details,handles,network_details,power,tcp_stats,wireless}`,
  `ffi/smbios/{table,types}`, `gpu`, `hardware/`, `network/{details,table}`,
  `process/{accessors,extra,gpu,inner,lifecycle,params,tasks}`,
  `system/{cpu,cpu_details,info,inner,memory,memory_details,process}`,
  `users/{groups}`, y el helper `parallel` basado en rayon de Windows.
- `platform/network_data/`: contadores y snapshots compartidos por todos los backends.
- Dominios de API: `system/{core,cpu,cpu_info,memory_info,process,process_ext,cgroup_info,virtualization,...}`, `disk/{drive,disks,kind}`, `component/{sensor,components}`, `network/{data,details,state,networks}`, `hardware/{battery,firmware,pci,sensor,...}`, `user/{account,group,users,groups}`.
- `support/`: `error.rs`, `debug/` (por dominio), `macros`, `utils`, `serde`,
  `impl_get_set`.
- `windows/process/`, `windows/system/`, `apple/system/`, `apple/macos/process/`,
  `freebsd/system/`, `netbsd/system/`: `inner` (impl blocks) + tests.

## Dominios por plataforma

Cada backend implementa el mismo conjunto de dominios:

- `system`, `process`, `cpu`
- `disk`, `component`, `gpu`
- `network`
- `users`, `groups`
- `motherboard`, `product`
- `hardware` (backend Linux, Windows y macOS parcial; stub en otras
  plataformas)

### Backend Apple/macOS

- Las claves de volúmenes de disco y los diccionarios CoreFoundation quedan
  encapsulados por `VolumeKey`/`VolumeProperties` en
  `platform/apple/ffi/disk.rs`; los módulos `disk/` solo ven valores Rust.
- `VolumeUrl` posee el `CFURL` retenido dentro de la capa FFI. Las claves IOKit
  de disco y las propiedades de IOPlatform viven en
  `platform/apple/macos/ffi/` y `platform/apple/ffi/io_kit.rs`.
- Los diccionarios de fuentes de energía de IOKit.ps se convierten a valores
  Rust planos en `platform/apple/ffi/power.rs`; el mapeo y la clasificación
  viven en `platform/apple/macos/hardware/power.rs`. Los detalles de enlace y
  los vecinos de la tabla de rutas de macOS se obtienen en
  `platform/apple/ffi/network.rs` y se mapean en
  `platform/apple/macos/network.rs`.
- Con `multithread`, el refresco de procesos de macOS y Linux actualiza las
  entradas existentes mediante referencias `&mut Process` disjuntas recogidas
  del mapa y crea los procesos nuevos sin tocar el mapa. Ningún worker recibe un
  `&mut HashMap` compartido. `apple-sandbox` mantiene el refresco de procesos
  secuencial.
- Se eliminaron los helpers `platform/apple/ffi/concurrency.rs` y
  `platform/linux/ffi/concurrency.rs`.

## Features

Las features de `Cargo.toml` seleccionan qué dominios se compilan. Ver
[features.md](features.md).

## Añadir una plataforma

1. Crear `src/platform/<nombre>/` con los módulos de dominio.
2. Registrarla en `src/platform/mod.rs` con `cfg_select!`.
3. Exponer el alias `sys` para que los módulos de dominio la usen.
Los objetivos no soportados fallan en compilación con `compile_error!`.
