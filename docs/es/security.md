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
- El parser de redes rechaza prefijos fuera del rango IPv4/IPv6, también vía
  serde.
- Las tablas DMI y las entradas EDID tienen límite de tamaño antes de parsear.
- Hay tests con datos truncados y basura; DMI, EDID, proc stat y diskstats tienen objetivos de `cargo-fuzz`.
- En Windows, terminar un proceso usa `TerminateProcess` directamente en lugar
  de lanzar `taskkill.exe`.
- GitHub Actions usa `contents: read` por defecto y están fijadas por SHA de commit.
- Un workflow mensual ejecuta `cargo audit`, `cargo deny` y la suite de seguridad.
- Dependabot vigila Cargo y GitHub Actions.

## Madurez y límites

El inventario hardware está implementado por el backend Linux en Linux y
Android (con cobertura parcial en Android). El resto de plataformas devuelve
`Error::Unsupported`. El código FFI necesita revisión y CI específicos por
plataforma. Las actions se referencian por tag; para entornos
de alta seguridad ya están fijadas por SHA en este repositorio.

## Reporte

Ver [SECURITY.md](../../SECURITY.md).
