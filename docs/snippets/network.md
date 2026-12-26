# Reading network information

```rust,no_run
# fn main() -> Result<(), Box<dyn std::error::Error>> {
use sinf::network::Networks;

let networks = Networks::new_with_refreshed_list()?;
for (name, data) in &networks {
    println!(
        "{}: down {} B / up {} B",
        name.to_string_lossy(),
        data.total_received(),
        data.total_transmitted(),
    );
    println!("mac: {:?}", data.mac_address());
    println!(
        "link: duplex={:?} carrier={:?} drops={}/{}",
        data.duplex(), data.carrier(), data.rx_dropped(), data.tx_dropped()
    );
    for ip in data.ip_networks() {
        println!("ip: {ip}");
    }
}
for neighbor in networks.neighbors() {
    println!(
        "neighbor {} mac={:?} iface={:?} state={} router={}",
        neighbor.ip, neighbor.mac_address, neighbor.interface,
        neighbor.state, neighbor.is_router
    );
}
# Ok(())
# }
```

`received()` and `transmitted()` return the delta since the previous refresh;
`total_received()` and `total_transmitted()` return accumulated counters.
`Networks::new_with_refreshed_addresses()` loads interface names, MAC addresses
and IP networks without link counters or wireless details; on Linux and Android
it avoids the full sysfs/wireless refresh.
