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

        let process_list = &mut self.process_list;

        #[cfg(feature = "gpu")]
        if (refresh_kind.gpu_usage() || refresh_kind.gpu_memory())
            && let Some(gpu_query) = self.gpu_query.as_mut()
        {
            gpu_query.refresh();
        }

        let mut new_entries = Vec::new();
        let mut existing_entries = Vec::new();
        for process_entry in &process_entries {
            let proc_id = Pid::from_u32(process_entry.pid);
            if filter_callback(proc_id, filter_array) {
                if process_list.contains_key(&proc_id) {
                    existing_entries.push((proc_id, process_entry));
                } else {
                    new_entries.push((proc_id, process_entry));
                }
            }
        }
        let mut num_procs = 0;

        // Existing processes keep their handles, I/O history and GPU counters.
        for (proc_id, process_entry) in existing_entries {
            if let Some(p) = process_list.get_mut(&proc_id) {
                p.inner.update(
                    refresh_kind,
                    nb_cpus,
                    now,
                    false,
                    process_entry.threads,
                    #[cfg(feature = "gpu")]
                    &mut self.gpu_query,
                );
                p.inner.parent = if process_entry.parent_pid == 0 {
                    None
                } else {
                    Some(Pid::from_u32(process_entry.parent_pid))
                };
                if p.inner.is_exited() {
                    p.inner.set_nonexistent();
                    p.inner.switch_updated();
                } else {
                    num_procs += 1;
                }
            }
        }

        // The first refresh usually creates every process entry. Building them
        // without the shared GPU query lets the Windows backend use its own
        // scoped-thread pool, then the GPU counters are attached sequentially.
        let new_processes = crate::sys::parallel::map(new_entries, |(proc_id, process_entry)| {
            let mut process = ProcessInner::from_process_entry(process_entry, now);
            process.update_without_gpu(refresh_kind, nb_cpus, now, false, process_entry.threads);
            process.parent = if process_entry.parent_pid == 0 {
                None
            } else {
                Some(Pid::from_u32(process_entry.parent_pid))
            };
            (proc_id, process)
        });

        #[cfg(feature = "gpu")]
        let mut new_pids = Vec::with_capacity(new_processes.len());
        for (proc_id, process) in new_processes {
            if process.is_exited() {
                continue;
            }
            num_procs += 1;
            #[cfg(feature = "gpu")]
            new_pids.push(proc_id);
            process_list.insert(proc_id, Process { inner: process });
        }

        #[cfg(feature = "gpu")]
        for proc_id in new_pids {
            if let Some(process) = process_list.get_mut(&proc_id) {
                process.inner.refresh_gpu(refresh_kind, &mut self.gpu_query);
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
