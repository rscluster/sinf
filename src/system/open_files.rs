use std::collections::HashMap;
use std::path::PathBuf;

use super::{Pid, System};

impl System {
    /// Returns the open files of each process in `pids` (batch form of
    /// [`super::Process::open_files_list`]).
    ///
    /// Windows reads the handle table once and omits processes it cannot open;
    /// Linux and Android read each process individually; other platforms return
    /// an empty map.
    pub fn open_files_lists(&self, pids: &[Pid]) -> HashMap<Pid, Vec<PathBuf>> {
        cfg_select! {
            windows => {
                crate::sys::open_files_lists(pids)
            }
            any(target_os = "linux", target_os = "android") => {
                pids.iter()
                    .filter_map(|&pid| {
                        let files = self.process(pid)?.open_files_list()?;
                        Some((pid, files))
                    })
                    .collect()
            }
            _ => {
                let _ = pids;
                HashMap::new()
            }
        }
    }
}
