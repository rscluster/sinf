# Features y plataformas

## Features de Cargo

| Feature | Por defecto | Propósito |
|---|---|---|
| `hardware` | sí | Inventario hardware: firmware, PCI, USB, energía, sensores, pantallas y almacenamiento. |
| `component` | sí | Componentes de hardware y sensores. |
| `disk` | sí | Discos y uso de disco. |
| `gpu` | sí | Información de GPU. |
| `network` | sí | Interfaces de red y tráfico. |
| `system` | sí | Sistema, CPU, memoria y procesos. |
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

Los objetivos no soportados se rechazan en tiempo de compilación con un error claro.

## Notas por plataforma

- **Contenedores Linux y WSL** pueden no exponer los dispositivos
  `hwmon`/`thermal` del host; los componentes pueden quedar vacíos o no
  coincidir con el host.
- **Sandbox de Apple**: usa `apple-sandbox` para evitar APIs restringidas en builds de App Store.
- **Multithread en Apple**: en macOS, `multithread` usa `rayon` para el refresco
  de procesos; `apple-sandbox` lo mantiene secuencial. Los montajes de red se
  filtran con `MNT_LOCAL` antes de cualquier consulta de propiedades
  CoreFoundation.
- **Raspberry Pi**: la compilación cruzada suele ser más rápida que compilar en
  el dispositivo. Ver [CONTRIBUTING.md](../../CONTRIBUTING.md#cross-compilation-raspberry-pi-example).
- **Inventario hardware** está implementado por el backend Linux en Linux y
  Android (con cobertura parcial en Android) y por el backend Windows (SMBIOS,
  SetupAPI y Win32). Windows deja vacías las secciones de firmware que el
  hipervisor omite. macOS, iOS, FreeBSD y NetBSD devuelven
  `Error::Unsupported` o campos vacíos.
- **Detalles extendidos de sistema, discos, red y procesos** (zram, NUMA, PSI,
  topología de CPU, particiones, salud/SMART de disco, rutas, DNS, sockets,
  wireless, namespaces y etiquetas de seguridad) están implementados en Linux
  y Android. Los campos SMART nativos normalmente requieren root o acceso
  equivalente al dispositivo crudo. Windows implementa un subconjunto nativo:
  caché de memoria, flags/topología/cachés/frecuencia de CPU, identidad de CPU
  y microcódigo, detección de virtualización, gobernador y frecuencia mínima
  desde el plan de energía, particiones, salud/SMART, opciones de montaje,
  contadores de I/O, rutas, DNS, sockets TCP/UDP, wireless (WLAN), vecinos
  ARP/NDP, carrier/descartes de enlace, prioridad/nice/afinidad/I/O/lista de
  ficheros abiertos de procesos, nivel de integridad del token, SID de grupos
  del token, número de hilos y estadísticas extendidas TCP, además de detalles
  de suministro de batería, puntos de disparo térmico ACPI, propiedades de
  enlace PCIe y nodo NUMA. Los campos no soportados devuelven valores básicos,
  colecciones vacías o `None`. macOS, iOS, FreeBSD y NetBSD usan el fallback
  básico.
- **El uso de red por proceso** es solo TCP. Linux/Android leen `TCP_INFO`;
  Windows usa estadísticas extendidas TCP, donde la recolección de bytes
  normalmente requiere privilegios de administrador. No incluye tráfico UDP ni
  de sockets Unix.
