use super::*;
use crate::sys::ffi::process::{KInfoProc, Kvm, WrapMap};
use crate::sys::ffi::system::{
    difftime, get_sys_value_str, get_system_info, load_average, now_secs,
};
use crate::sys::process::get_exe;
use crate::sys::utils::c_buf_to_os_string;
use std::path::Path;

impl SystemInner {
    pub(crate) fn new() -> Result<Self, Error> {
        Ok(Self {
            process_list: HashMap::with_capacity(200),
            mem_total: 0,
            mem_free: 0,
            mem_available: 0,
            mem_used: 0,
            swap_total: 0,
            swap_used: 0,
            system_info: SystemInfo::new(),
            cpus: CpusWrapper::new(),
        })
    }

    pub(crate) fn refresh_memory_specifics(&mut self, refresh_kind: MemoryRefreshKind) {
        if refresh_kind.ram() {
            if self.mem_total == 0 {
                self.mem_total = self.system_info.get_total_memory();
            }
            self.mem_used = self.system_info.get_used_memory();
            self.mem_free = self.system_info.get_free_memory();
            self.mem_available = self.system_info.get_available_memory();
        }
        if refresh_kind.swap() {
            let (swap_used, swap_total) = self.system_info.get_swap_info();
            self.swap_total = swap_total;
            self.swap_used = swap_used;
        }
    }

    pub(crate) fn cgroup_limits(&self) -> Option<crate::CGroupLimits> {
        None
    }

    pub(crate) fn refresh_cpu_specifics(&mut self, refresh_kind: CpuRefreshKind) {
        self.cpus.refresh(refresh_kind)
    }

    pub(crate) fn refresh_cpu_list(&mut self, refresh_kind: CpuRefreshKind) {
        self.cpus = CpusWrapper::new();
        self.cpus.refresh(refresh_kind);
    }

    pub(crate) fn refresh_processes_specifics(
        &mut self,
        processes_to_update: ProcessesToUpdate<'_>,
        refresh_kind: ProcessRefreshKind,
    ) -> usize {
        self.refresh_procs(processes_to_update, refresh_kind)
    }

    // Shared portion; move it into a common file to avoid duplication.

    pub(crate) fn processes(&self) -> &HashMap<Pid, Process> {
        &self.process_list
    }

    pub(crate) fn processes_mut(&mut self) -> &mut HashMap<Pid, Process> {
        &mut self.process_list
    }

    pub(crate) fn process(&self, pid: Pid) -> Option<&Process> {
        self.process_list.get(&pid)
    }

    pub(crate) fn global_cpu_usage(&self) -> f32 {
        self.cpus.global_cpu_usage
    }

    pub(crate) fn cpus(&self) -> &[Cpu] {
        &self.cpus.cpus
    }

    pub(crate) fn total_memory(&self) -> u64 {
        self.mem_total
    }

    pub(crate) fn free_memory(&self) -> u64 {
        self.mem_free
    }

    pub(crate) fn available_memory(&self) -> u64 {
        self.mem_available
    }

    pub(crate) fn used_memory(&self) -> u64 {
        self.mem_used
    }

    pub(crate) fn total_swap(&self) -> u64 {
        self.swap_total
    }

    pub(crate) fn free_swap(&self) -> u64 {
        self.swap_total - self.swap_used
    }

    pub(crate) fn used_swap(&self) -> u64 {
        self.swap_used
    }

    pub(crate) fn uptime() -> Result<u64, Error> {
        Ok(difftime(now_secs(), Self::boot_time()? as _) as u64)
    }

    pub(crate) fn boot_time() -> Result<u64, Error> {
        crate::platform::bsd::ffi::system::boot_time()
    }

    pub(crate) fn load_average() -> Result<LoadAvg, Error> {
        match load_average() {
            Some(loads) => Ok(LoadAvg {
                one: loads[0],
                five: loads[1],
                fifteen: loads[2],
            }),
            None => Err(Error::from("getloadavg failed")),
        }
    }

    pub(crate) fn name() -> Result<String, Error> {
        let mut os_type: [c_int; 2] = [0; 2];
        init_mib(b"kern.ostype\0", &mut os_type);
        Ok(get_system_info(&os_type).unwrap_or_else(|| "FreeBSD".to_owned()))
    }

    pub(crate) fn os_version() -> Result<String, Error> {
        let mut os_release: [c_int; 2] = [0; 2];
        init_mib(b"kern.osrelease\0", &mut os_release);
        // Returns values such as "13.0-RELEASE"; keep everything before the "-".
        match get_system_info(&os_release).and_then(|s| s.split('-').next().map(|s| s.to_owned())) {
            Some(info) => Ok(info),
            None => Err(Error::Other("failed to retrieve OS version".into())),
        }
    }

    pub(crate) fn long_os_version() -> Result<String, Error> {
        let mut os_release: [c_int; 2] = [0; 2];
        init_mib(b"kern.version\0", &mut os_release);
        match get_system_info(&os_release) {
            Some(info) => Ok(info),
            None => Err(Error::Other("failed to retrieve long OS version".into())),
        }
    }

    pub(crate) fn host_name() -> Result<String, Error> {
        let mut hostname: [c_int; 2] = [0; 2];
        init_mib(b"kern.hostname\0", &mut hostname);
        match get_system_info(&hostname) {
            Some(info) => Ok(info),
            None => Err(Error::Other("failed to retrieve host name".into())),
        }
    }

    pub(crate) fn kernel_version() -> Result<String, Error> {
        let mut kern_version: libc::c_int = 0;
        if get_sys_value_by_name(b"kern.osrevision\0", &mut kern_version) {
            Ok(kern_version.to_string())
        } else {
            Err(Error::Other("failed to retrieve kernel version".into()))
        }
    }

    pub(crate) fn distribution_id() -> String {
        std::env::consts::OS.to_owned()
    }

    pub(crate) fn distribution_id_like() -> Vec<String> {
        Vec::new()
    }

    pub(crate) fn kernel_name() -> Option<&'static str> {
        Some("FreeBSD")
    }

    pub(crate) fn cpu_arch() -> Option<String> {
        let mut arch_str: [libc::c_char; 32] = [0; 32];
        let mib = [libc::CTL_HW as _, libc::HW_MACHINE as _];

        get_sys_value_str(&mib, &mut arch_str).and_then(|arch| arch.into_string().ok())
    }

    pub(crate) fn physical_core_count() -> Result<usize, Error> {
        let mut physical_core_count: u32 = 0;

        if get_sys_value_by_name(b"hw.ncpu\0", &mut physical_core_count) {
            Ok(physical_core_count as _)
        } else {
            Err(Error::Other(
                "failed to retrieve physical core count".into(),
            ))
        }
    }

    pub(crate) fn open_files_limit() -> Result<usize, Error> {
        let mut value = 0u32;
        if get_sys_value_by_name(b"kern.maxfilesperproc\0", &mut value) {
            Ok(value as _)
        } else {
            Err(Error::Other("failed to retrieve open files limit".into()))
        }
    }
}

impl SystemInner {
    fn refresh_procs(
        &mut self,
        processes_to_update: ProcessesToUpdate<'_>,
        refresh_kind: ProcessRefreshKind,
    ) -> usize {
        let (op, arg) = match processes_to_update {
            ProcessesToUpdate::Some(&[]) => return 0,
            ProcessesToUpdate::Some(&[pid]) => (libc::KERN_PROC_PID, pid.as_u32() as c_int),
            _ => (libc::KERN_PROC_PROC, 0),
        };

        let Some(kd) = self.system_info.take_kd() else {
            return 0;
        };
        let Some(kvm_procs) = kd.processes(op, arg) else {
            sinf_debug!("kvm_getprocs returned nothing...");
            self.system_info.kd = Some(kd);
            return 0;
        };

        #[inline(always)]
        fn real_filter(e: &KInfoProc, filter: &[Pid]) -> bool {
            filter.contains(&Pid(e.ki_pid))
        }

        #[inline(always)]
        fn empty_filter(_e: &KInfoProc, _filter: &[Pid]) -> bool {
            true
        }

        #[allow(clippy::type_complexity)]
        let (filter, filter_callback): (
            &[Pid],
            &(dyn Fn(&KInfoProc, &[Pid]) -> bool + Sync + Send),
        ) = match processes_to_update {
            ProcessesToUpdate::All => (&[], &empty_filter),
            ProcessesToUpdate::Some(pids) => {
                if pids.is_empty() {
                    self.system_info.kd = Some(kd);
                    return 0;
                }
                (pids, &real_filter)
            }
        };

        let nb_updated = AtomicUsize::new(0);

        let new_processes = {
            #[cfg(feature = "multithread")]
            use rayon::iter::{ParallelIterator, ParallelIterator as IterTrait};
            #[cfg(not(feature = "multithread"))]
            use std::iter::Iterator as IterTrait;

            let kvm_procs = kvm_procs.as_slice();
            let fscale = self.system_info.fscale;
            let page_size = self.system_info.page_size as isize;
            let now = get_now();
            let proc_list = WrapMap::new(&mut self.process_list);

            IterTrait::filter_map(crate::support::utils::into_iter(kvm_procs), |kproc| {
                if !filter_callback(kproc, filter) {
                    return None;
                }
                let ret = crate::sys::process::get_process_data(
                    kproc,
                    &proc_list,
                    page_size,
                    fscale,
                    now,
                    refresh_kind,
                )
                .ok()?;
                nb_updated.fetch_add(1, Ordering::Relaxed);
                ret
            })
            .collect::<Vec<_>>()
        };

        for process in new_processes {
            self.process_list.insert(process.inner.pid, process);
        }

        let Some(kvm_procs) = kd.processes(op, arg) else {
            self.system_info.kd = Some(kd);
            return nb_updated.into_inner();
        };
        for kproc in kvm_procs.as_slice() {
            if let Some(process) = self.process_list.get_mut(&Pid(kproc.ki_pid)) {
                add_missing_proc_info(&mut self.system_info, kproc, process, refresh_kind, &kd);
            }
        }
        self.system_info.kd = Some(kd);
        nb_updated.into_inner()
    }
}

fn add_missing_proc_info(
    system_info: &mut SystemInfo,
    kproc: &KInfoProc,
    proc_: &mut Process,
    refresh_kind: ProcessRefreshKind,
    kd: &Kvm,
) {
    {
        let proc_inner = &mut proc_.inner;
        let cmd_needs_update = refresh_kind
            .cmd()
            .needs_update(|| proc_inner.cmd.is_empty());
        if proc_inner.name.is_empty() || cmd_needs_update {
            let cmd = kd.argv(kproc);

            if !cmd.is_empty() {
                // First, try to retrieve the name from the command line.
                let p = Path::new(&cmd[0]);
                if let Some(name) = p.file_name() {
                    name.clone_into(&mut proc_inner.name);
                }

                if cmd_needs_update {
                    proc_inner.cmd = cmd;
                }
            }
        }
        get_exe(&mut proc_inner.exe, proc_inner.pid, refresh_kind);
        system_info.get_proc_missing_info(kproc, proc_inner, refresh_kind);
        if proc_inner.name.is_empty() {
            // The name can be cut short because the `ki_comm` field size is limited, so the command line is preferred whenever possible.
            proc_inner.name = c_buf_to_os_string(&kproc.ki_comm);
        }
        if refresh_kind
            .environ()
            .needs_update(|| proc_inner.environ.is_empty())
        {
            proc_inner.environ = kd.environ(kproc);
        }
    }
}
