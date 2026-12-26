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
memoria. Linux y Android usan las rutas optimizadas; otros backends caen a los
constructores completos.
