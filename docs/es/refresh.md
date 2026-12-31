# Modelo de refresco

La mayoría de valores se calculan a partir de la diferencia entre dos lecturas.
Mantén la misma instancia de `System` y llama a un método de refresco antes de leer.

```rust
use sinf::system::System;

let mut sys = System::new_all().unwrap();
sys.refresh_all();
println!("memoria usada: {}", sys.used_memory());
```

## Métodos principales

| Método | Refresca |
|---|---|
| `refresh_all` | Todo lo habilitado. |
| `refresh_memory` / `refresh_memory_specifics` | RAM y swap. |
| `refresh_cpu_usage` / `refresh_cpu_all` / `refresh_cpu_specifics` | Uso y lista de CPU. |
| `refresh_processes` / `refresh_processes_specifics` | Lista de procesos. |
| `refresh_specifics` | Dominios elegidos con `RefreshKind`. |

Discos, redes y componentes tienen sus propios métodos `refresh`.

## Intervalo mínimo de CPU

El uso de CPU necesita dos muestras. Espera al menos `MINIMUM_CPU_UPDATE_INTERVAL`
entre lecturas:

```rust
use sinf::system::System;

let mut sys = System::new().unwrap();
loop {
    sys.refresh_cpu_usage();
    std::thread::sleep(sinf::system::MINIMUM_CPU_UPDATE_INTERVAL);
}
```

El valor cambia según el SO (por ejemplo 200 ms en Linux).

`CpuRefreshKind` acepta además un `min_interval` opcional en Linux, Android y
macOS (`with_min_interval(Duration)` / `without_min_interval()`); el valor por
defecto no cambia. Usa `Duration::ZERO` para forzar una actualización o un
intervalo corto si el llamador controla el muestreo:

```rust
use std::time::Duration;
use sinf::system::{CpuRefreshKind, System};

let mut sys = System::new().unwrap();
sys.refresh_cpu_specifics(
    CpuRefreshKind::nothing()
        .with_usage()
        .with_min_interval(Duration::from_millis(25)),
);
```

Otros backends mantienen por ahora su valor por defecto. En macOS el override
también reduce el mínimo de muestreo de CPU por proceso. El llamador debe elegir
un intervalo lo bastante grande para obtener un delta de CPU útil.

## Almacenamiento de disco rápido en macOS

En macOS, `DiskRefreshKind::nothing().with_storage().with_fast_storage()` omite
la costosa consulta de capacidad para uso importante y lee capacidad disponible
simple; consulta el snippet de discos. Por defecto y con `everything()` se
mantiene la ruta exacta.

## Instantáneas selectivas

`Hardware::new_with_specifics(HardwareRefreshKind)` carga solo las secciones de
inventario seleccionadas. `Networks::new_with_refreshed_addresses()` devuelve
nombres de interfaz, MACs y redes IP sin contadores ni detalles wireless, y
`Gpus::new_with_refreshed_names()` devuelve nombres de vendor/modelo sin uso ni
memoria. Linux y Android usan las rutas optimizadas, macOS respeta los loaders
selectivos de hardware y otros backends caen a los constructores completos.

`Gpus::new_with_refreshed_list_without_vulkan()` es una variante opt-in de
Linux/Android que combina nombres con datos sysfs de AMD y NVML de NVIDIA cuando
están disponibles sin cargar Vulkan; las GPUs que necesitarían Vulkan conservan
el nombre con uso y memoria `None`. `Components::refresh_temperatures()` refresca
solo las temperaturas de componentes ya listados sin reescanear sysfs, y
`System::process_network_usages(&pids)` es la forma por lotes de
`Process::network_usage()` (un único volcado TCP en Linux/Android para todos los
PIDs).
