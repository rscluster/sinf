use serde::ser::SerializeStruct;
use serde::{Serialize, Serializer};

impl Serialize for crate::Pid {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_u32(self.as_u32())
    }
}

impl Serialize for crate::Process {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        #[cfg(feature = "gpu")]
        let len = 39;
        #[cfg(not(feature = "gpu"))]
        let len = 37;

        let mut state = serializer.serialize_struct("Process", len)?;
        state.serialize_field("name", &self.name().to_string_lossy())?;
        state.serialize_field("cmd", &self.cmd())?;
        state.serialize_field("exe", &self.exe())?;
        state.serialize_field("pid", &self.pid())?;
        state.serialize_field("cgroup_limits", &self.cgroup_limits())?;
        state.serialize_field("environ", &self.environ())?;
        state.serialize_field("cwd", &self.cwd())?;
        state.serialize_field("root", &self.root())?;
        state.serialize_field("memory", &self.memory())?;
        state.serialize_field("virtual_memory", &self.virtual_memory())?;
        state.serialize_field("parent", &self.parent())?;
        state.serialize_field("status", &self.status())?;
        state.serialize_field("start_time", &self.start_time())?;
        state.serialize_field("run_time", &self.run_time())?;
        state.serialize_field("cpu_usage", &self.cpu_usage())?;
        state.serialize_field("accumulated_cpu_time", &self.accumulated_cpu_time())?;
        state.serialize_field("disk_usage", &self.disk_usage())?;
        state.serialize_field("user_id", &self.user_id())?;
        state.serialize_field("effective_user_id", &self.effective_user_id())?;
        state.serialize_field("group_id", &self.group_id())?;
        state.serialize_field("effective_group_id", &self.effective_group_id())?;
        state.serialize_field("session_id", &self.session_id())?;
        state.serialize_field("tasks", &self.tasks())?;
        state.serialize_field("thread_kind", &self.thread_kind())?;
        state.serialize_field("exists", &self.exists())?;
        state.serialize_field("open_files", &self.open_files())?;
        state.serialize_field("open_files_limit", &self.open_files_limit())?;
        state.serialize_field("limits", &self.limits())?;
        state.serialize_field("capabilities", &self.capabilities())?;
        state.serialize_field("seccomp_mode", &self.seccomp_mode())?;
        state.serialize_field("no_new_privs", &self.no_new_privs())?;
        state.serialize_field("oom_score", &self.oom_score())?;
        state.serialize_field("oom_score_adj", &self.oom_score_adj())?;
        state.serialize_field("supplementary_groups", &self.supplementary_groups())?;
        state.serialize_field("thread_count", &self.thread_count())?;
        state.serialize_field("cgroup_path", &self.cgroup_path())?;
        state.serialize_field("cgroup", &self.cgroup())?;
        #[cfg(feature = "gpu")]
        {
            state.serialize_field("gpu_usage", &self.gpu_usage())?;
            state.serialize_field("gpu_memory", &self.gpu_memory())?;
        }
        state.end()
    }
}

impl Serialize for crate::Cpu {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serialize_struct!(
            serializer,
            "Cpu",
            5,
            "usage" => self.usage(),
            "name" => self.name(),
            "vendor_id" => self.vendor_id(),
            "brand" => self.brand(),
            "frequency" => self.frequency(),
        )
    }
}

impl Serialize for crate::System {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serialize_struct!(
            serializer,
            "System",
            26,
            "global_cpu_usage" => self.global_cpu_usage(),
            "cpus" => self.cpus(),
            "physical_core_count" => Self::physical_core_count().ok(),
            "total_memory" => self.total_memory(),
            "free_memory" => self.free_memory(),
            "available_memory" => self.available_memory(),
            "used_memory" => self.used_memory(),
            "total_swap" => self.total_swap(),
            "free_swap" => self.free_swap(),
            "used_swap" => self.used_swap(),
            "uptime" => Self::uptime().ok(),
            "boot_time" => Self::boot_time().ok(),
            "load_average" => Self::load_average().ok(),
            "name" => Self::name().ok(),
            "kernel_version" => Self::kernel_version().ok(),
            "os_version" => Self::os_version().ok(),
            "long_os_version" => Self::long_os_version().ok(),
            "distribution_id" => Self::distribution_id(),
            "distribution_id_like" => Self::distribution_id_like(),
            "kernel_long_version" => Self::kernel_long_version().ok(),
            "host_name" => Self::host_name().ok(),
            "cpu_arch" => Self::cpu_arch(),
            "open_files_limit" => Self::open_files_limit().ok(),
            "cgroup_limits" => self.cgroup_limits(),
            "cgroup_details" => self.cgroup_details(),
            "virtualization" => Self::virtualization(),
        )
    }
}

impl Serialize for crate::Motherboard {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serialize_struct!(
            serializer,
            "Motherboard",
            5,
            "name" => self.name(),
            "vendor_name" => self.vendor_name(),
            "version" => self.version(),
            "serial_number" => self.serial_number(),
            "asset_tag" => self.asset_tag(),
        )
    }
}

impl Serialize for crate::Product {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serialize_struct!(
            serializer,
            "Product",
            7,
            "name" => Self::name().ok(),
            "family" => Self::family().ok(),
            "serial_number" => Self::serial_number().ok(),
            "stock_keeping_unit" => Self::stock_keeping_unit().ok(),
            "uuid" => Self::uuid().ok(),
            "version" => Self::version().ok(),
            "vendor_name" => Self::vendor_name().ok(),
        )
    }
}

impl Serialize for crate::ThreadKind {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let (index, variant) = match *self {
            Self::Kernel => (0, "Kernel"),
            Self::Userland => (1, "Userland"),
        };

        serializer.serialize_unit_variant("ThreadKind", index, variant)
    }
}

impl Serialize for crate::Signal {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let (index, variant) = match *self {
            Self::Hangup => (0, "Hangup"),
            Self::Interrupt => (1, "Interrupt"),
            Self::Quit => (2, "Quit"),
            Self::Illegal => (3, "Illegal"),
            Self::Trap => (4, "Trap"),
            Self::Abort => (5, "Abort"),
            Self::IOT => (6, "IOT"),
            Self::Bus => (7, "Bus"),
            Self::FloatingPointException => (8, "FloatingPointException"),
            Self::Kill => (9, "Kill"),
            Self::User1 => (10, "User1"),
            Self::Segv => (11, "Segv"),
            Self::User2 => (12, "User2"),
            Self::Pipe => (13, "Pipe"),
            Self::Alarm => (14, "Alarm"),
            Self::Term => (15, "Term"),
            Self::Child => (16, "Child"),
            Self::Continue => (17, "Continue"),
            Self::Stop => (18, "Stop"),
            Self::TSTP => (19, "TSTP"),
            Self::TTIN => (20, "TTIN"),
            Self::TTOU => (21, "TTOU"),
            Self::Urgent => (22, "Urgent"),
            Self::XCPU => (23, "XCPU"),
            Self::XFSZ => (24, "XFSZ"),
            Self::VirtualAlarm => (25, "VirtualAlarm"),
            Self::Profiling => (26, "Profiling"),
            Self::Winch => (27, "Winch"),
            Self::IO => (28, "IO"),
            Self::Poll => (29, "Poll"),
            Self::Power => (30, "Power"),
            Self::Sys => (31, "Sys"),
        };

        serializer.serialize_unit_variant("Signal", index, variant)
    }
}

impl Serialize for crate::ProcessStatus {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let (index, variant, maybe_value) = match *self {
            Self::Idle => (0, "Idle", None),
            Self::Run => (1, "Run", None),
            Self::Sleep => (2, "Sleep", None),
            Self::Stop => (3, "Stop", None),
            Self::Zombie => (4, "Zombie", None),
            Self::Tracing => (5, "Tracing", None),
            Self::Dead => (6, "Dead", None),
            Self::Wakekill => (7, "Wakekill", None),
            Self::Waking => (8, "Waking", None),
            Self::Parked => (9, "Parked", None),
            Self::LockBlocked => (10, "LockBlocked", None),
            Self::UninterruptibleDiskSleep => (11, "UninterruptibleDiskSleep", None),
            Self::Suspended => (12, "Suspended", None),
            Self::Unknown(n) => (13, "Unknown", Some(n)),
        };

        if let Some(ref value) = maybe_value {
            serializer.serialize_newtype_variant("ProcessStatus", index, variant, value)
        } else {
            serializer.serialize_unit_variant("ProcessStatus", index, variant)
        }
    }
}
