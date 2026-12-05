use crate::{
    Cpu, CpuRefreshKind, Error, LoadAvg, MemoryRefreshKind, Pid, Process, ProcessInner,
    ProcessRefreshKind, ProcessesToUpdate,
};

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, SystemTime};

use crate::platform::bsd::ffi::system::init_mib;
use crate::sys::cpu::CpusWrapper;
use crate::sys::ffi::process::{Kvm, Procstat};
use crate::sys::ffi::system::{get_sys_value, get_sys_value_by_name};

use libc::c_int;

#[doc = "Minimum interval used internally by `sinf` when refreshing CPU time. The value differs between operating systems."]
pub const MINIMUM_CPU_UPDATE_INTERVAL: Duration = Duration::from_millis(200);

pub(crate) struct SystemInner {
    process_list: HashMap<Pid, Process>,
    mem_total: u64,
    mem_free: u64,
    mem_available: u64,
    mem_used: u64,
    swap_total: u64,
    swap_used: u64,
    system_info: SystemInfo,
    cpus: CpusWrapper,
}

mod inner;

#[derive(Debug)]
struct Zfs {
    enabled: bool,
    mib_arcstats_size: [c_int; 5],
}

impl Zfs {
    fn new() -> Self {
        let mut zfs = Self {
            enabled: false,
            mib_arcstats_size: Default::default(),
        };
        init_mib(
            b"kstat.zfs.misc.arcstats.size\0",
            &mut zfs.mib_arcstats_size,
        );
        let mut arc_size: u64 = 0;
        if get_sys_value(&zfs.mib_arcstats_size, &mut arc_size) {
            zfs.enabled = arc_size != 0;
        }
        zfs
    }

    fn arc_size(&self) -> Option<u64> {
        if self.enabled {
            let mut arc_size: u64 = 0;
            get_sys_value(&self.mib_arcstats_size, &mut arc_size);
            Some(arc_size)
        } else {
            None
        }
    }
}

/// Simplifies access to system information.
struct SystemInfo {
    hw_physical_memory: [c_int; 2],
    page_size: c_int,
    virtual_page_count: [c_int; 4],
    virtual_wire_count: [c_int; 4],
    virtual_active_count: [c_int; 4],
    virtual_cache_count: [c_int; 4],
    virtual_inactive_count: [c_int; 4],
    virtual_free_count: [c_int; 4],
    buf_space: [c_int; 2],
    kd: Option<Kvm>,
    /// From the FreeBSD manual: "The kernel fixed-point scale factor".
    fscale: f32,
    procstat: Option<Procstat>,
    zfs: Zfs,
}

impl SystemInfo {
    fn new() -> Self {
        let mut si = SystemInfo {
            hw_physical_memory: Default::default(),
            page_size: 0,
            virtual_page_count: Default::default(),
            virtual_wire_count: Default::default(),
            virtual_active_count: Default::default(),
            virtual_cache_count: Default::default(),
            virtual_inactive_count: Default::default(),
            virtual_free_count: Default::default(),
            buf_space: Default::default(),
            kd: None,
            fscale: 0.,
            procstat: None,
            zfs: Zfs::new(),
        };
        let mut fscale: c_int = 0;
        if !get_sys_value_by_name(b"kern.fscale\0", &mut fscale) {
            // Default value used by htop.
            fscale = 2048;
        }
        si.fscale = fscale as f32;

        if !get_sys_value_by_name(b"vm.stats.vm.v_page_size\0", &mut si.page_size) {
            sinf_debug!("failed to get page size, memory information retrieval will be limited");
            si.page_size = 0;
        }

        init_mib(b"hw.physmem\0", &mut si.hw_physical_memory);
        init_mib(b"vm.stats.vm.v_page_count\0", &mut si.virtual_page_count);
        init_mib(b"vm.stats.vm.v_wire_count\0", &mut si.virtual_wire_count);
        init_mib(
            b"vm.stats.vm.v_active_count\0",
            &mut si.virtual_active_count,
        );
        init_mib(b"vm.stats.vm.v_cache_count\0", &mut si.virtual_cache_count);
        init_mib(
            b"vm.stats.vm.v_inactive_count\0",
            &mut si.virtual_inactive_count,
        );
        init_mib(b"vm.stats.vm.v_free_count\0", &mut si.virtual_free_count);
        init_mib(b"vfs.bufspace\0", &mut si.buf_space);

        si
    }

    fn get_kd(&mut self) -> Option<&Kvm> {
        if self.kd.is_none() {
            self.kd = Kvm::open();
            if self.kd.is_none() {
                sinf_debug!("`kvm_openfiles` failed, system information retrieval will be limited");
            }
        }
        self.kd.as_ref()
    }

    fn take_kd(&mut self) -> Option<Kvm> {
        if self.kd.is_none() {
            self.kd = Kvm::open();
            if self.kd.is_none() {
                sinf_debug!("`kvm_openfiles` failed, system information retrieval will be limited");
            }
        }
        self.kd.take()
    }

    /// Returns (used, total).
    fn get_swap_info(&mut self) -> (u64, u64) {
        // FreeBSD documentation: https://man.freebsd.org/cgi/man.cgi?query=kvm_getswapinfo&sektion=3&n=1
        let page_size = self.page_size as u64;
        let Some(kd) = self.get_kd() else {
            return (0, 0);
        };
        match kd.swap_info() {
            Some((used, total)) => (
                used.saturating_mul(page_size),
                total.saturating_mul(page_size),
            ),
            None => (0, 0),
        }
    }

    fn get_total_memory(&self) -> u64 {
        let mut nb_pages: libc::c_uint = 0;
        if get_sys_value(&self.virtual_page_count, &mut nb_pages) {
            return u64::from(nb_pages).saturating_mul(self.page_size as _);
        }

        // Fallback: this includes all available memory, not only the memory available to users.
        let mut total_memory: libc::c_ulong = 0;
        get_sys_value(&self.hw_physical_memory, &mut total_memory);
        total_memory as u64
    }

    fn get_used_memory(&self) -> u64 {
        let mut mem_active: libc::c_uint = 0;
        let mut mem_wire: libc::c_uint = 0;

        get_sys_value(&self.virtual_active_count, &mut mem_active);
        get_sys_value(&self.virtual_wire_count, &mut mem_wire);

        let mut mem_wire = u64::from(mem_wire).saturating_mul(self.page_size as _);
        // Subtract "ZFS ARC" from "wired memory": it belongs to cache, but the kernel reports it as "wired memory".
        if let Some(arc_size) = self.zfs.arc_size() {
            mem_wire = mem_wire.saturating_sub(arc_size);
        }
        u64::from(mem_active)
            .saturating_mul(self.page_size as _)
            .saturating_add(mem_wire)
    }

    fn get_free_memory(&self) -> u64 {
        let mut free_mem: libc::c_uint = 0;

        get_sys_value(&self.virtual_free_count, &mut free_mem);

        u64::from(free_mem).saturating_mul(self.page_size as _)
    }

    fn get_available_memory(&self) -> u64 {
        let mut buffers_mem: libc::c_long = 0;
        let mut inactive_mem: libc::c_uint = 0;
        let mut cached_mem: libc::c_uint = 0;
        let mut free_mem: libc::c_uint = 0;

        get_sys_value(&self.buf_space, &mut buffers_mem); // In bytes.
        get_sys_value(&self.virtual_inactive_count, &mut inactive_mem);
        get_sys_value(&self.virtual_cache_count, &mut cached_mem);
        get_sys_value(&self.virtual_free_count, &mut free_mem);

        (buffers_mem as u64)
            .saturating_add(u64::from(inactive_mem).saturating_mul(self.page_size as _))
            .saturating_add(u64::from(cached_mem).saturating_mul(self.page_size as _))
            .saturating_add(u64::from(free_mem).saturating_mul(self.page_size as _))
    }

    #[allow(clippy::collapsible_if)] // Kept for readability.
    fn get_proc_missing_info(
        &mut self,
        kproc: &libc::kinfo_proc,
        proc_: &mut ProcessInner,
        refresh_kind: ProcessRefreshKind,
    ) {
        let mut done = 0;
        let cwd_needs_update = refresh_kind.cwd().needs_update(|| proc_.cwd().is_none());
        let root_needs_update = refresh_kind.root().needs_update(|| proc_.root().is_none());
        if cwd_needs_update {
            done += 1;
        }
        if root_needs_update {
            done += 1;
        }
        if done == 0 {
            return;
        }
        if self.procstat.is_none() {
            self.procstat = Procstat::open();
            if self.procstat.is_none() {
                sinf_debug!("procstat_open_sysctl failed");
                return;
            }
        }

        let mut procstat = self.procstat.take().expect("procstat was opened above");
        let files = procstat.files(kproc);
        self.procstat = Some(procstat);

        for file in files {
            if file.flags & libc::PS_FST_UFLAG_CDIR != 0 {
                if cwd_needs_update && let Some(path) = file.path {
                    proc_.cwd = Some(PathBuf::from(path));
                    done -= 1;
                }
            } else if file.flags & libc::PS_FST_UFLAG_RDIR != 0 {
                if root_needs_update && let Some(path) = file.path {
                    proc_.root = Some(PathBuf::from(path));
                    done -= 1;
                }
            }
            if done == 0 {
                break;
            }
        }
    }
}

fn get_now() -> u64 {
    SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map(|n| n.as_secs())
        .unwrap_or(0)
}
