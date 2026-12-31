# Lectura de información de GPU

```rust,no_run
# fn main() -> Result<(), Box<dyn std::error::Error>> {
use sinf::gpu::Gpus;

let gpus = Gpus::new_with_refreshed_list()?;
for gpu in &gpus {
    println!(
        "{:?} ({:?}): {:?} / {:?} bytes at {:?}%",
        gpu.model(),
        gpu.vendor(),
        gpu.used_memory(),
        gpu.total_memory(),
        gpu.usage(),
    );
    println!("pci: {:?}", gpu.pci());
}
# Ok(())
# }
```

El soporte de GPU depende de la plataforma y de los drivers disponibles. Las
GPUs Apple M-series reportan una dirección PCI sintética.
`Gpus::new_with_refreshed_names()` carga solo los nombres de vendor/modelo sin
detalle de uso ni memoria; en Linux y Android evita la inicialización de
NVML/Vulkan, y en Windows enumera adaptadores DXGI sin crear la consulta PDH de
GPU Engine. En Windows esa consulta se crea de forma perezosa en el primer
`refresh()` completo (o `new_with_refreshed_list()`), nunca en `new()` ni en el
constructor de solo nombres.
