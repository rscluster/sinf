use super::*;
use crate::sys::ffi::process::process_entries;

impl SystemInner {
    pub(crate) fn refresh_processes_specifics(
        &mut self,
        processes_to_update: ProcessesToUpdate<'_>,
        refresh_kind: ProcessRefreshKind,
    ) -> usize {
        #[inline(always)]
        fn real_filter(e: Pid, filter: &[Pid]) -> bool {
            filter.contains(&e)
        }

        #[inline(always)]
        fn empty_filter(_e: Pid, _filter: &[Pid]) -> bool {
            true
        }

        #[allow(clippy::type_complexity)]
        let (filter_array, filter_callback): (
            &[Pid],
            &(dyn Fn(Pid, &[Pid]) -> bool + Sync + Send),
        ) = match processes_to_update {
            ProcessesToUpdate::All => (&[], &empty_filter),
            ProcessesToUpdate::Some(pids) => {
                if pids.is_empty() {
                    return 0;
                }
                (pids, &real_filter)
            }
        };

        let now = get_now();

        let nb_cpus = if refresh_kind.cpu() {
            self.cpus.len() as u64
        } else {
            0
        };

        let Some(process_entries) = process_entries() else {
            sinf_debug!("Error capturing process snapshot");
            return 0;
        };

        let mut num_procs = 0; // Tracks the number of updated processes.
        let process_list = &mut self.process_list;

        #[cfg(feature = "gpu")]
        if (refresh_kind.gpu_usage() || refresh_kind.gpu_memory())
            && let Some(gpu_query) = self.gpu_query.as_mut()
        {
            gpu_query.refresh();
        }

        for process_entry in &process_entries {
            let proc_id = Pid::from_u32(process_entry.pid);

            if filter_callback(proc_id, filter_array) {
                // The process is already listed.
                if let Some(p) = process_list.get_mut(&proc_id) {
                    // Update it with the most recent information.
                    let p = &mut p.inner;
                    p.update(
                        refresh_kind,
                        nb_cpus,
                        now,
                        false,
                        process_entry.threads,
                        #[cfg(feature = "gpu")]
                        &mut self.gpu_query,
                    );

                    // Update the parent process.
                    let parent = if process_entry.parent_pid == 0 {
                        None
                    } else {
                        Some(Pid::from_u32(process_entry.parent_pid))
                    };

                    p.parent = parent;
                } else {
                    // Build a new 'ProcessInner' from the Windows process entry.
                    let mut p = ProcessInner::from_process_entry(process_entry, now);
                    p.update(
                        refresh_kind,
                        nb_cpus,
                        now,
                        false,
                        process_entry.threads,
                        #[cfg(feature = "gpu")]
                        &mut self.gpu_query,
                    );
                    process_list.insert(proc_id, Process { inner: p });
                }

                num_procs += 1;
            }
        }

        num_procs
    }

    pub(crate) fn processes(&self) -> &HashMap<Pid, Process> {
        &self.process_list
    }

    pub(crate) fn processes_mut(&mut self) -> &mut HashMap<Pid, Process> {
        &mut self.process_list
    }

    pub(crate) fn process(&self, pid: Pid) -> Option<&Process> {
        self.process_list.get(&pid)
    }
}
