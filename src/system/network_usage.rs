use std::collections::HashMap;

use super::{Pid, ProcessNetwork, System};

impl System {
    /// Returns TCP traffic for each requested process (batch form of
    /// [`super::Process::network_usage`]).
    ///
    /// On Linux and Android the TCP socket table is dumped once for all
    /// processes. Windows falls back to per-process queries; other platforms
    /// return an empty map.
    pub fn process_network_usages(&self, pids: &[Pid]) -> HashMap<Pid, ProcessNetwork> {
        cfg_select! {
            any(target_os = "linux", target_os = "android") => {
                crate::sys::process::network_usages(self.processes(), pids)
            }
            _ => {
                pids.iter()
                    .filter_map(|&pid| {
                        let usage = self.process(pid)?.network_usage()?;
                        Some((pid, usage))
                    })
                    .collect()
            }
        }
    }
}
