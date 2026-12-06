use super::*;

impl SystemInner {
    #[cfg(any(target_os = "ios", feature = "apple-sandbox"))]
    pub(crate) fn refresh_processes_specifics(
        &mut self,
        _processes_to_update: ProcessesToUpdate<'_>,
        _refresh_kind: ProcessRefreshKind,
    ) -> usize {
        0
    }

    #[cfg(all(target_os = "macos", not(feature = "apple-sandbox")))]
    pub(crate) fn refresh_processes_specifics(
        &mut self,
        processes_to_update: ProcessesToUpdate<'_>,
        refresh_kind: ProcessRefreshKind,
    ) -> usize {
        use crate::support::utils::into_iter;
        use crate::sys::process::{create_process, update_existing_process};
        use std::collections::HashSet;

        #[cfg(feature = "multithread")]
        use rayon::iter::ParallelIterator;

        let Some(pids) = get_proc_list() else {
            return 0;
        };

        #[inline(always)]
        fn real_filter(e: Pid, filter: &[Pid]) -> bool {
            filter.contains(&e)
        }

        #[inline(always)]
        fn empty_filter(_e: Pid, _filter: &[Pid]) -> bool {
            true
        }

        #[allow(clippy::type_complexity)]
        let (filter, filter_callback): (&[Pid], &(dyn Fn(Pid, &[Pid]) -> bool + Sync + Send)) =
            match processes_to_update {
                ProcessesToUpdate::All => (&[], &empty_filter),
                ProcessesToUpdate::Some(pids_to_refresh) => {
                    if pids_to_refresh.is_empty() {
                        return 0;
                    }
                    (pids_to_refresh, &real_filter)
                }
            };

        let mut requested_set = HashSet::with_capacity(pids.len());
        let requested: Vec<Pid> = pids
            .into_iter()
            .filter(|&pid| filter_callback(pid, filter))
            .filter(|&pid| requested_set.insert(pid))
            .collect();
        let nb_updated = requested.len();
        let mut new_pids = Vec::new();
        for &pid in &requested {
            if !self.process_list.contains_key(&pid) {
                new_pids.push(pid);
            }
        }

        let now = get_now();
        let port = self.port;
        let time_interval = self.clock_info.as_mut().map(|c| c.get_time_interval(port));
        let timebase_to_ms = self
            .clock_info
            .as_ref()
            .map(|c| c.timebase_to_ms)
            .unwrap_or_default();

        let replacements: Vec<Process> = {
            // `values_mut()` yields disjoint `&mut Process` references, so
            // updating them in parallel is sound.
            let existing: Vec<&mut Process> = self
                .process_list
                .values_mut()
                .filter(|process| requested_set.contains(&process.pid()))
                .collect();
            into_iter(existing)
                .filter_map(|process| {
                    update_existing_process(
                        process,
                        time_interval,
                        now,
                        refresh_kind,
                        timebase_to_ms,
                    )
                })
                .collect()
        };

        let new_entries: Vec<Process> = into_iter(new_pids)
            .filter_map(|pid| create_process(pid, now, refresh_kind, timebase_to_ms))
            .collect();

        for process in replacements.into_iter().chain(new_entries) {
            self.process_list.insert(process.pid(), process);
        }

        #[cfg(feature = "gpu")]
        if refresh_kind.gpu_usage() {
            // GPU usage is refreshed for all processes at once.
            super::gpu::get_processes_gpu_usage(&mut self.process_list);
        }

        nb_updated
    }

    // COMMON PART Move this into a "common" file to avoid duplication.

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
