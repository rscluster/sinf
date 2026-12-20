# Notas de seguridad

`sinf` lee el estado local del sistema a través de interfaces del SO. No abre
conexiones de red, no ejecuta código remoto y no modifica el sistema.

## Modelo de amenazas

Las entradas principales son archivos gestionados por el kernel y syscalls
(`/proc`, `/sys`, `sysctl`, Win32/WMI, IOKit). Se tratan como datos
potencialmente malformados, no como una frontera de privilegios: si el kernel
está comprometido, la librería también lo está.

Riesgos relevantes:

- panic o asignación sin límite con datos DMI/EDID/proc truncados;
- identificadores fuera de rango (prefijos IP, MAC, PIDs);
- FFI insegura en las fronteras de plataforma;
- ejecución accidental de comandos o búsquedas en PATH;
- dependencias vulnerables o yanked;
- actions de CI comprometidas o workflows con permisos excesivos.

## Endurecimiento aplicado

- Los módulos públicos usan `#![forbid(unsafe_code)]`; el acceso al SO está detrás de wrappers seguros de plataforma.
- La FFI de discos de Apple resuelve las claves CoreFoundation solo dentro de
  `ffi/`, omite claves/valores ausentes, rechaza claves NULL y comprueba el tipo
  antes de convertir. Los nombres de dispositivo se terminan en NUL antes de
  `IOBSDNameMatching`.
- La FFI de suministros de energía de Apple comprueba el tipo de los valores
  CoreFoundation de IOKit.ps antes de convertirlos a datos Rust planos, y el
  parseo de vecinos de macOS valida los límites de `sockaddr` contra el tamaño
  del mensaje de rutas proporcionado por el kernel.
- El parseo de procesos de macOS lee el buffer `vip_path` completo y limita los
  argumentos de proceso y los buffers de grupos. macOS y Linux refrescan
  procesos sobre entradas `&mut Process` disjuntas en vez de compartir un mapa
  mutable.
- El parser de redes rechaza prefijos fuera del rango IPv4/IPv6, también vía
  serde.
- Las tablas DMI y las entradas EDID tienen límite de tamaño antes de parsear.
- Hay tests con datos truncados y basura; DMI, EDID, proc stat y diskstats tienen objetivos de `cargo-fuzz`.
- En Windows, terminar un proceso usa `TerminateProcess` directamente en lugar
  de lanzar `taskkill.exe`.
- La enumeración de ficheros abiertos duplica handles con `PROCESS_DUP_HANDLE` y
  resuelve rutas con `GetFinalPathNameByHandleW`; no solicita privilegios
  adicionales.
- Las estadísticas de bytes TCP usan `SetPerTcpConnectionEStats`, que
  normalmente requiere privilegios de administrador. La librería informa del
  número de sockets y deja los bytes a cero cuando no puede activar la
  recolección.
- GitHub Actions usa `contents: read` por defecto y están fijadas por SHA de commit.
- El workflow de seguridad se ejecuta en cada push y pull request a `main` y
  también mensualmente. Audita el `Cargo.lock` commiteado tal cual está con
  `cargo audit --deny warnings` y
  `cargo deny check advisories bans licenses sources` (crates yanked denegados),
  ejecuta la suite de seguridad (`cargo test --locked --features serde --test security`)
  y ejecuta el job de fuzz.
- Dependabot vigila Cargo y GitHub Actions (rama destino `dev`).

## Madurez y límites

El inventario hardware está implementado por el backend Linux en Linux y
Android (con cobertura parcial en Android), por el backend Windows mediante
SMBIOS, SetupAPI y Win32, y parcialmente por el backend de macOS mediante
IOKit.ps y SMC/HID. El inventario Windows puede exponer seriales, asset tags e
IDs de monitor; los suministros de macOS pueden exponer seriales de batería;
redáctalos antes de registrarlos. iOS, FreeBSD y NetBSD devuelven
`Error::Unsupported`. El código FFI necesita revisión específica por
plataforma. Las actions están fijadas por SHA de commit.

## Reporte

Ver [SECURITY.md](../../SECURITY.md).
