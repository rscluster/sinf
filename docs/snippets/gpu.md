# Reading GPU information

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

GPU support depends on the platform and on the available drivers. Apple
M-series GPUs report a synthetic PCI address. `Gpus::new_with_refreshed_names()`
loads vendor/model names from PCI IDs without usage or memory detail; on Linux
and Android it skips NVML/Vulkan initialization, and on Windows it enumerates
DXGI adapters without creating the PDH GPU-engine query. On Windows that query
is created lazily by the first full `refresh()` (or `new_with_refreshed_list()`),
never by `new()` or the names-only constructor.
