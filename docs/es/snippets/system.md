# Lectura de información del sistema

Crea un `System`, refréscalo y lee los valores:

```rust,no_run
# fn main() -> Result<(), Box<dyn std::error::Error>> {
use sinf::system::{RefreshKind, System};

let mut sys = System::new_with_specifics(RefreshKind::everything())?;
sys.refresh_all();

println!("{} {}", System::name()?, System::os_version()?);
println!("memory: {} / {} bytes", sys.used_memory(), sys.total_memory());
println!("cpus: {}", sys.cpus().len());
let virtualization = System::virtualization();
println!(
    "virtualization: hypervisor={:?} container={:?}",
    virtualization.hypervisor, virtualization.container
);
if let Some(cgroup) = sys.cgroup_details() {
    println!("cgroup v{} {} memory={:?}", cgroup.version, cgroup.path, cgroup.memory);
}

for (pid, process) in sys.processes() {
    println!("[{pid}] {:?}", process.name());
}
# Ok(())
# }
```

Los valores basados en diferencias (uso de CPU, procesos, tráfico de red)
necesitan dos refrescos. Mantén viva la misma instancia de `System` durante
toda la vida del programa en vez de recrearla en cada consulta.

## Valores por plataforma

Los métodos de información estática devuelven cadenas dependientes de la
plataforma:

| método | Linux | Android | macOS | Windows |
|---|---|---|---|---|
| `System::name` | `"Ubuntu"` | `"Pixel 9 Pro"` | `"Darwin"` | `"Windows"` |
| `System::kernel_version` | `"6.8.0-48-generic"` | `"6.1.84-android14-11"` | `"24.1.0"` | `"20348"` |
| `System::os_version` | `"24.04"` | `"15"` | `"15.1.1"` | `"10 (20348)"` |
| `System::long_os_version` | `"Linux (Ubuntu 24.04)"` | `"Android 15 on Pixel 9 Pro"` | `"macOS 15.1.1 Sequoia"` | `"Windows Server 2022 Datacenter"` |
| `System::distribution_id` | `"ubuntu"` | `"android"` | `"macos"` | `"windows"` |

`System::distribution_id_like` devuelve IDs como `["rhel", "fedora"]` en CentOS
o `["debian"]` en Ubuntu.

`System::kernel_long_version` formatea el nombre y la versión del kernel, por
ejemplo `"Linux 6.12.13-200.fc41.x86_64"` o `"Windows OS Build 20348.2227"`.
