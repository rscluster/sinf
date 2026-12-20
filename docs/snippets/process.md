# Reading process information

```rust,no_run
# fn main() -> Result<(), Box<dyn std::error::Error>> {
use sinf::system::{Pid, System};

let sys = System::new_all()?;
let Some(process) = sys.process(Pid::from(1337)) else {
    return Ok(());
};

println!("name:  {:?}", process.name());
println!("exe:   {:?}", process.exe());
println!("cmd:   {:?}", process.cmd());
println!("usage: {}%", process.cpu_usage());
println!("disk:  {:?}", process.disk_usage());
println!("threads: {:?}", process.thread_count());
if let Some(caps) = process.capabilities() {
    println!("cap_eff: {:#x}", caps.effective);
}
if let Some(cgroup) = process.cgroup() {
    println!("cgroup: v{} {} memory={:?}", cgroup.version, cgroup.path, cgroup.memory);
}
# Ok(())
# }
```

To stop a process and wait for it:

```rust,no_run
# fn main() -> Result<(), Box<dyn std::error::Error>> {
use sinf::system::{Pid, System};

let sys = System::new_all()?;
let Some(process) = sys.process(Pid::from(1337)) else {
    return Ok(());
};
if process.kill() {
    if let Some(status) = process.wait() {
        println!("exited with {status:?}");
    }
}
# Ok(())
# }
```

Processes are refreshed with `System::refresh_processes` or
`System::refresh_processes_specifics`. Some data (user, environment, cwd, root,
cmd) can be refreshed conditionally with `ProcessRefreshKind`.
