# Convenciones estructurales

Este documento es la referencia de dónde va el código y cómo se divide. El
objetivo es que un cambio en un dominio o backend no obligue a tocar los demás.

## Mapa de directorios

```text
src/
├── lib.rs              # atributos del crate, wiring público, re-export de Error
├── internal/           # helpers solo del crate
│   ├── reexports.rs    # re-exports usados por los backends
│   ├── fuzzing.rs      # helpers de fuzzing ocultos (Linux + feature fuzzing)
│   └── tests.rs        # tests de compatibilidad del crate
├── prelude.rs          # solo re-exports de conveniencia
├── common/             # tipos compartidos (DiskUsage, Uid, Gid)
├── component/          # API pública: Component, Components
├── disk/               # API pública: Disk, Disks, DiskKind, DiskRefreshKind
├── hardware/           # inventory: firmware, PCI, USB, power, sensors, displays, storage
├── gpu/                # API pública: Gpu, Gpus, PCI + datos de vendor
├── network/            # API pública: Networks, NetworkData, direcciones
├── system/             # API pública: System, Process, Cpu, Pid, refresh kinds
├── user/               # API pública: User, Group, Users, Groups
├── support/            # internals: error, debug/, macros, utils, serde
└── platform/           # backends por SO, seleccionados como `crate::sys`
    ├── mod.rs          # despacho con cfg_select!
    ├── linux/          # Linux + Android
    ├── freebsd/  netbsd/
    ├── windows/
    ├── unix/           # helpers Unix compartidos (users, groups, errno, utils)
    ├── bsd/            # helpers compartidos FreeBSD/NetBSD
    └── apple/          # internals compartidos macOS/iOS + overrides
```

## Estructura de backends

Los módulos de plataforma son jerárquicos y se dividen por responsabilidad:

- `apple/`: lógica en `cpu/`, `disk/{inner,list,new,tests}`, `gpu/`, `process/`,
  `system/`, `users.rs`; bindings crudos en
  `ffi/{disk,gpu,io_kit,mach,network,objc,power,process,system,users}.rs` y
  `macos/ffi/{cpu,disk,hid,smc,system}.rs`; `sandbox/` para stubs restringidos.
  Los accesores de claves/propiedades de volúmenes viven en `ffi/disk.rs`
  (`VolumeKey`/`VolumeProperties`). macOS añade `macos/hardware/{mod,power}.rs`
  (suministros de energía vía IOKit.ps) y `macos/network.rs` (detalles de
  enlace y vecinos ARP/NDP).
- `bsd/`: `component`, `gpu`, `network`, `system_common` compartidos, más
  `ffi/{system,process}.rs`.
- `freebsd/`, `netbsd/`: lógica en `disk/`, `network`, `process`, `system/`,
  `cpu`; bindings sysctl/kvm/ioctl en `ffi/{disk,network,process,system,utils}.rs`.
- `linux/`: lógica en `cpu/`, `disk/`, `gpu/` (`names`, `nvidia`, `sysfs`, `vulkan`), `network/` (`addresses`, `details`, `nl80211`,
  `state`, `sysfs`, `wireless`, `neighbors`, `tests`), `process/` (`details`,
  `extra`, `gpu`, `inner`, `network`, `refresh`, `status`, `tests`), `system/`
  (`cpu_details`, `memory_details`, `virtualization`, `inner`, `info`,
  `info_methods`, `state`, `tests`), `cgroup/` (`details`, `limits`, `parse`,
  `types`, `tests`), `hardware/`; bindings crudos en `ffi/{disk,netlink,process,smart,system,text,wireless}.rs`
  y `ffi/gpu/`.
- `windows/`: lógica en `component/`, `cpu/`, `disk/` (`details`, `enumerate`,
  `inner`), `gpu/`, `hardware/`, `network/` (`details`, `table`), `process/`
  (`extra`, `tasks`), `system/` (`cpu_details`, `memory_details`), `users/`,
  más el módulo `parallel` exclusivo de Windows; bindings Win32/COM/WMI/SMBIOS
  en `ffi/{component,cpu,cpu_times,disk,disk_details,gpu,handle,handles,network,network_details,power,process,sid,system,tcp_stats,user,wireless}.rs`
  y `ffi/smbios/`.
- `network_data/`: contadores y snapshots de interfaz compartidos por todos los backends.
- `gpu/vendor/`: lookup y rangos en `ids/` (`below_1000`, `range_*`).

`docs/` nunca contiene código necesario para compilar. Las guías de uso están
en `docs/snippets/`; arquitectura, estructura y API en `docs/en/` y `docs/es/`.


## Dónde encontrar cada cosa

| Buscas | Archivo |
|---|---|
| Wiring de módulos públicos | `src/lib.rs` |
| Re-exports internos | `src/internal/reexports.rs` |
| Helpers de fuzzing | `src/internal/fuzzing.rs` |
| Tests del crate | `src/internal/tests.rs` |
| Re-exports públicos | `src/prelude.rs` |
| API de sistema/procesos/CPU | `src/system/` |
| API de discos, componentes, GPU, red, usuarios, hardware | `src/{disk,component,gpu,network,user,hardware}/` |
| IDs y tipos de uso compartidos | `src/common/` |
| Wrappers de Linux | `src/platform/linux/ffi/{system,disk,netlink,wireless,smart,process}.rs` |
| Bindings GPU Linux | `src/platform/linux/ffi/gpu/` |
| Wrappers de red Unix | `src/platform/unix/ffi/network.rs` |
| Wrappers de red Windows | `src/platform/windows/ffi/{network,network_details,wireless}.rs` |
| Wrappers de disco Windows | `src/platform/windows/ffi/{disk,disk_details}.rs` |
| Tiempos de CPU / handles / TCP stats / energía Windows | `src/platform/windows/ffi/{cpu_times,handles,tcp_stats,power}.rs` |
| Consulta por lote de ficheros abiertos | `src/system/open_files.rs` |
| Inventario hardware Windows | `src/platform/windows/hardware/` |
| Helper paralelo Windows | `src/platform/windows/parallel.rs` |
| Bindings FFI Apple/BSD | `src/platform/<os>/ffi/` |
| FFI de volúmenes Apple | `src/platform/apple/ffi/disk.rs` |
| FFI de suministros de energía Apple | `src/platform/apple/ffi/power.rs` |
| FFI de procesos Apple | `src/platform/apple/ffi/process.rs` |
| FFI de plataforma macOS | `src/platform/apple/macos/ffi/` |
| Inventario hardware macOS | `src/platform/apple/macos/hardware/` |
| Detalles de red y vecinos macOS | `src/platform/apple/macos/network.rs` |
| Refresco paralelo de procesos macOS | `src/platform/apple/system/process.rs` |
| Refresco paralelo de procesos Linux | `src/platform/linux/process/refresh/mod.rs` |
| Límites/capabilities/ruta cgroup de procesos Linux | `src/platform/linux/process/details.rs` |
| Detalles de cgroup Linux | `src/platform/linux/cgroup/details.rs` |
| Vecinos de red Linux | `src/platform/linux/network/neighbors.rs` |
| Detección de virtualización Linux | `src/platform/linux/system/virtualization.rs` |
| Tipos públicos de cgroup y virtualización | `src/system/cgroup_info.rs`, `src/system/virtualization.rs` |
| Parseo SMBIOS Windows | `src/platform/windows/ffi/smbios/` |
| IDs de vendor PCI | `src/gpu/vendor/ids/` |
| Tipo de error | `src/support/error.rs` |
| Implementaciones Debug | `src/support/debug/` |
| Detalles inseguros | solo `src/platform/**/ffi/` |
| Referencia de API | `docs/es/api.md` |
| Referencia de IDs PCI | `docs/es/reference/pci-vendor-ids.md` |
| Reglas de seguridad/FFI | `docs/es/security.md` |

## Reglas de capas

| Capa | Puede depender de | No debe depender de |
|---|---|---|
| `lib.rs`, `prelude.rs` | módulos públicos, `support::Error` | internals de plataforma |
| dominios (`system`, `disk`, ...) | `common`, `support`, `crate::sys` | otros dominios |
| `common` | `support` | dominios o backends |
| `platform::*` | `support`, `common`, módulos compartidos | módulos públicos de dominio |
| `support` | std, crates externas opcionales | dominios o backends |

Cada dominio está detrás de su feature de Cargo. Debe compilar con solo esa
feature; no referenciar tipos de otro dominio opcional salvo que estén en
`common` o los re-exporte `crate::sys`.

## Reglas de división de archivos

- `mod.rs` solo hace wiring: declaraciones `mod`, visibilidad y re-exports.
- API pública: un tipo por archivo cuando el dominio tiene varios
  (`sensor.rs`, `drive.rs`, `kind.rs`, `account.rs`, `group.rs`, ...).
- Las colecciones (`Users`, `Groups`, `Disks`, `Components`, `Gpus`) usan los
  macros `impl_collection_*!` para `Deref`/`DerefMut`/`IntoIterator`.
- Backends de plataforma:
  - `mod.rs`: módulo expuesto y wiring con `cfg_select!`.
  - `inner.rs`: bloques `impl` sobre tipos `*Inner`.
  - `helpers.rs` / `parse.rs` / `stats.rs`: helpers puros por responsabilidad.
  - `tests.rs`: tests unitarios.
- Dividir un archivo al pasar ~500–600 líneas o al mezclar dos
  responsabilidades. Las tablas de datos se dividen por rangos, como en
  `gpu/vendor/ids/range_*`.
- Preferir nombres exactos: `error.rs` para un tipo de error, `sysctl.rs`
  para wrappers sysctl, `network/` para red y `sandbox/` para stubs
  restringidos de Apple.
- Mantener la implementación Apple compartida en `platform/apple/`. La usan
  macOS e iOS; duplicarla crearía dos fuentes de verdad.


## Frontera de seguridad FFI

Los módulos públicos de dominio (`system`, `disk`, `component`, `gpu`,
`network`, `user`, `hardware`, `common`) usan `#![forbid(unsafe_code)]`. Todo
el acceso al SO está detrás de wrappers seguros de `platform`. Todos los
bloques `unsafe` viven bajo `src/platform/**/ffi/` y no exponen punteros crudos,
longitudes sin validar ni handles externos prestados. Linux usa
`platform/linux/ffi/<dominio>.rs` para syscalls, ioctls y símbolos cargados,
mientras la orquestación y el parseo permanecen en `platform/linux/<dominio>/`.
Los wrappers de red compartidos están en `platform/unix/ffi/network.rs` y
`platform/windows/ffi/network.rs`.

Las primitivas compartidas (handles RAII, buffers comprobados, conversión de
strings) viven en los módulos de plataforma; cada wrapper devuelve su tipo
concreto en vez de un único tipo de respuesta genérico.

En Apple, los módulos de dominio nunca importan tipos de CoreFoundation ni
IOKit: los metadatos de volúmenes se exponen con `VolumeProperties`/`VolumeUrl`,
y `macos/ffi/` solo re-exporta valores Rust. En Apple y Linux, el refresco de
procesos con `multithread` paraleliza entradas `&mut Process` disjuntas en vez
de compartir un mapa mutable; `apple-sandbox` lo mantiene secuencial.

## Política de dependencias

- Mantener el grafo por defecto lo más pequeño posible: el build Linux por
  defecto solo depende de `libc`.
- No añadir un crate para algo que std o la API del SO puedan hacer
  directamente. Preferir lecturas directas de archivos, llamadas `libc`, Win32
  e IOKit.
- Las dependencias opcionales van tras features y desactivadas por defecto
  (`serde`, `multithread`).
- Evitar crates envoltorio en rutas de refresco/lectura; los macros son de
  compilación y deben expandir a acceso directo a campos o llamadas directas.
- Las dev-dependencies solo se permiten para tests y benchmarks.
- Cualquier dependencia nueva debe justificar tamaño binario, tiempo de
  compilación, MSRV, mantenimiento y por qué std/API del SO no bastan.

## Reglas de visibilidad

- Tipos de API pública: `pub`.
- Internals de backend: `pub(crate)` solo si otro backend o dominio los
  necesita; si no, `pub(super)`.
- Sin imports wildcard en código nuevo. Los re-exports wildcard solo se
  permiten en `prelude`, wiring de `mod.rs` y los hubs documentados de
  `support`.
- Los tipos `*Inner` son detalle de implementación y no aparecen en firmas
  públicas.

## Reglas de documentación

- Las guías de uso van en `docs/snippets/<dominio>.md` y se incluyen en el
  tipo principal con `#[doc = include_str!("...")]`.
- Las docs de método describen el contrato y las advertencias semánticas en
  pocas líneas.
- Las matrices de plataformas, formatos de identificadores y ejemplos largos
  van en la guía, no en cada método.
- Los ejemplos de las guías usan `rust,ignore`; son documentación, no doctests.
- Los ejemplos ejecutables viven en `tests/test.rs`; los casos que deben fallar
  al compilar se cubren con tests unitarios o `trybuild` si se añaden.
- No hay cabecera de licencia por archivo; la licencia vive en `LICENSE`.
- Los comentarios y docs son de dos líneas como máximo; una línea siempre que
  el contrato sea obvio.

## Reglas de features

- Dominios: `component`, `disk`, `gpu`, `network`, `system`, `user`.
- Transversales: `serde`, `multithread`, `debug`.
- Cada dominio debe pasar
  `cargo check --no-default-features --features <dominio>`.
- Los objetivos no soportados fallan en compilación con `compile_error!`.

## Añadir un dominio

1. Crear `src/<dominio>/mod.rs` con los tipos públicos y re-exports.
2. Añadir la feature en `Cargo.toml` y el `pub mod` en `lib.rs`.
3. Añadir `*Inner` y el `impl` en `platform/<os>/<dominio>.rs`.
4. Los objetivos no soportados fallan en compilación con `compile_error!`.
5. Añadir una guía en `docs/snippets/<dominio>.md` y un test en `tests/`.
6. Verificar la feature aislada y la matriz completa.

## Añadir una plataforma

1. Crear `src/platform/<os>/` con los módulos de dominio.
2. Registrarla en `src/platform/mod.rs` con `cfg_select!` y exponer `sys`.
3. Reutilizar `platform/unix`, `platform/bsd` o `platform/apple` cuando el
   código sea realmente compartido.
4. Añadir cobertura de CI para el nuevo objetivo.

## Checklist de revisión

- ¿El cambio pertenece a un dominio, `common`, `support` o `platform`?
- ¿Compila solo con la feature afectada?
- ¿El archivo está bajo el umbral y dividido por responsabilidad?
- ¿Docs cortas en el método y detalle en la guía?
- ¿Los comentarios siguen teniendo como máximo dos líneas?
