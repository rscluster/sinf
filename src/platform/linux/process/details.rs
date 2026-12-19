use std::fs;
use std::path::PathBuf;

use crate::{Gid, ProcessCapabilities, ProcessLimit, ProcessLimits};

use super::ProcessInner;

const LIMIT_LABELS: &[&str] = &[
    "Max cpu time",
    "Max file size",
    "Max data size",
    "Max stack size",
    "Max core file size",
    "Max resident set",
    "Max processes",
    "Max open files",
    "Max locked memory",
    "Max address space",
    "Max file locks",
    "Max pending signals",
    "Max msgqueue size",
    "Max nice priority",
    "Max realtime priority",
    "Max realtime timeout",
];

fn parse_limit_token(token: Option<&str>) -> Option<Option<u64>> {
    match token? {
        "unlimited" => Some(None),
        value => value.parse::<u64>().ok().map(Some),
    }
}

fn parse_limits(content: &str) -> ProcessLimits {
    let mut limits = ProcessLimits::default();

    for line in content.lines() {
        let line = line.trim_end();
        let Some((label, rest)) = LIMIT_LABELS.iter().find_map(|label| {
            let rest = line.strip_prefix(label)?;
            rest.as_bytes()
                .first()
                .is_some_and(u8::is_ascii_whitespace)
                .then(|| (*label, rest.trim_start()))
        }) else {
            continue;
        };
        let mut fields = rest.split_whitespace();
        let Some(soft) = parse_limit_token(fields.next()) else {
            continue;
        };
        let Some(hard) = parse_limit_token(fields.next()) else {
            continue;
        };
        let limit = ProcessLimit { soft, hard };

        match label {
            "Max cpu time" => limits.max_cpu_time = Some(limit),
            "Max file size" => limits.max_file_size = Some(limit),
            "Max data size" => limits.max_data_size = Some(limit),
            "Max stack size" => limits.max_stack_size = Some(limit),
            "Max core file size" => limits.max_core_file_size = Some(limit),
            "Max resident set" => limits.max_resident_set = Some(limit),
            "Max processes" => limits.max_processes = Some(limit),
            "Max open files" => limits.max_open_files = Some(limit),
            "Max locked memory" => limits.max_locked_memory = Some(limit),
            "Max address space" => limits.max_address_space = Some(limit),
            "Max file locks" => limits.max_file_locks = Some(limit),
            "Max pending signals" => limits.max_pending_signals = Some(limit),
            "Max msgqueue size" => limits.max_msgqueue_size = Some(limit),
            "Max nice priority" => limits.max_nice_priority = Some(limit),
            "Max realtime priority" => limits.max_realtime_priority = Some(limit),
            "Max realtime timeout" => limits.max_realtime_timeout = Some(limit),
            _ => {}
        }
    }

    limits
}

fn parse_hex(value: &str) -> Option<u64> {
    let value = value.trim();
    let value = value
        .strip_prefix("0x")
        .or_else(|| value.strip_prefix("0X"))
        .unwrap_or(value);
    u64::from_str_radix(value, 16).ok()
}

fn parse_capabilities(content: &str) -> Option<ProcessCapabilities> {
    let mut inheritable = None;
    let mut permitted = None;
    let mut effective = None;
    let mut bounding = None;
    let mut ambient = None;

    for line in content.lines() {
        let Some((key, value)) = line.split_once(':') else {
            continue;
        };
        match key.trim() {
            "CapInh" => inheritable = parse_hex(value),
            "CapPrm" => permitted = parse_hex(value),
            "CapEff" => effective = parse_hex(value),
            "CapBnd" => bounding = parse_hex(value),
            "CapAmb" => ambient = parse_hex(value),
            _ => {}
        }
    }

    Some(ProcessCapabilities {
        inheritable: inheritable?,
        permitted: permitted?,
        effective: effective?,
        bounding: bounding?,
        ambient,
    })
}

fn status_field<'a>(content: &'a str, name: &str) -> Option<&'a str> {
    content.lines().find_map(|line| {
        let (key, value) = line.split_once(':')?;
        (key.trim() == name).then(|| value.trim())
    })
}

fn parse_seccomp(content: &str) -> Option<u32> {
    status_field(content, "Seccomp")?.parse().ok()
}

fn parse_no_new_privs(content: &str) -> Option<bool> {
    match status_field(content, "NoNewPrivs")? {
        "0" => Some(false),
        "1" => Some(true),
        _ => None,
    }
}

fn parse_supplementary_groups(content: &str) -> Option<Vec<Gid>> {
    let value = status_field(content, "Groups")?;
    value
        .split_whitespace()
        .map(|token| token.parse::<Gid>().ok())
        .collect()
}

fn parse_thread_count(content: &str) -> Option<u32> {
    status_field(content, "Threads")?.parse().ok()
}

fn read_i32_file(path: PathBuf) -> Option<i32> {
    fs::read_to_string(path).ok()?.trim().parse().ok()
}

impl ProcessInner {
    fn read_status(&self) -> Option<String> {
        fs::read_to_string(self.proc_path.join("status")).ok()
    }

    pub(crate) fn limits(&self) -> Option<ProcessLimits> {
        let content = fs::read_to_string(self.proc_path.join("limits")).ok()?;
        Some(parse_limits(&content))
    }

    pub(crate) fn capabilities(&self) -> Option<ProcessCapabilities> {
        let content = self.read_status()?;
        parse_capabilities(&content)
    }

    pub(crate) fn seccomp_mode(&self) -> Option<u32> {
        let content = self.read_status()?;
        parse_seccomp(&content)
    }

    pub(crate) fn no_new_privs(&self) -> Option<bool> {
        let content = self.read_status()?;
        parse_no_new_privs(&content)
    }

    pub(crate) fn oom_score(&self) -> Option<i32> {
        read_i32_file(self.proc_path.join("oom_score"))
    }

    pub(crate) fn oom_score_adj(&self) -> Option<i32> {
        read_i32_file(self.proc_path.join("oom_score_adj"))
    }

    pub(crate) fn supplementary_groups(&self) -> Option<Vec<Gid>> {
        let content = self.read_status()?;
        parse_supplementary_groups(&content)
    }

    pub(crate) fn thread_count(&self) -> Option<u32> {
        let content = self.read_status()?;
        parse_thread_count(&content)
    }

    pub(crate) fn cgroup_path(&self) -> Option<String> {
        crate::sys::cgroup::cgroup_path_for_process(&self.proc_path)
    }

    pub(crate) fn cgroup(&self) -> Option<crate::CGroupDetails> {
        crate::sys::cgroup::details_for_process(&self.proc_path)
    }
}

#[cfg(test)]
mod tests {
    use std::fs::write;

    use tempfile::tempdir;

    use crate::{Gid, Pid, Process, ProcessCapabilities, ProcessLimit};

    use super::{ProcessInner, parse_limits};

    const LIMITS_FIXTURE: &str = "\
Limit                     Soft Limit           Hard Limit           Units     
Max cpu time              unlimited            unlimited            seconds   
Max file size             unlimited            unlimited            bytes     
Max data size             unlimited            unlimited            bytes     
Max stack size            8388608              unlimited            bytes     
Max core file size        0                    unlimited            bytes     
Max resident set          unlimited            unlimited            bytes     
Max processes             253156               253156               processes 
Max open files            524288               524288               files     
Max locked memory         8388608              8388608              bytes     
Max address space         unlimited            unlimited            bytes     
Max file locks            unlimited            unlimited            locks     
Max pending signals       253156               253156               signals   
Max msgqueue size         819200               819200               bytes     
Max nice priority         0                    0                    
Max realtime priority     0                    0                    
Max realtime timeout      unlimited            unlimited            us        
";

    #[test]
    fn parses_limits_fixture() {
        let limits = parse_limits(LIMITS_FIXTURE);
        assert_eq!(
            limits.max_cpu_time,
            Some(ProcessLimit {
                soft: None,
                hard: None
            })
        );
        assert_eq!(
            limits.max_stack_size,
            Some(ProcessLimit {
                soft: Some(8_388_608),
                hard: None
            })
        );
        assert_eq!(
            limits.max_processes,
            Some(ProcessLimit {
                soft: Some(253_156),
                hard: Some(253_156)
            })
        );
        assert_eq!(
            limits.max_nice_priority,
            Some(ProcessLimit {
                soft: Some(0),
                hard: Some(0)
            })
        );
        assert_eq!(limits.max_realtime_timeout.unwrap().soft, None);
    }

    #[test]
    fn parses_proc_fixture_files() {
        let dir = tempdir().unwrap();
        write(dir.path().join("limits"), LIMITS_FIXTURE).unwrap();
        write(
            dir.path().join("status"),
            "Name:\ttest\n\
             Groups:\t10 20 30 \n\
             Threads:\t4\n\
             CapInh:\t0000000000000010\n\
             CapPrm:\t0000000000000020\n\
             CapEff:\t0000000000000030\n\
             CapBnd:\t000001ffffffffff\n\
             CapAmb:\t0000000000000040\n\
             NoNewPrivs:\t1\n\
             Seccomp:\t2\n",
        )
        .unwrap();
        write(dir.path().join("oom_score"), "321\n").unwrap();
        write(dir.path().join("oom_score_adj"), "-500\n").unwrap();
        write(dir.path().join("cgroup"), "0::/system.slice/demo.scope\n").unwrap();

        let process = Process {
            inner: ProcessInner::new(Pid(123), dir.path().to_path_buf()),
        };

        let limits = process.limits().unwrap();
        assert_eq!(limits.max_open_files.unwrap().soft, Some(524_288));
        assert_eq!(
            process.capabilities(),
            Some(ProcessCapabilities {
                inheritable: 0x10,
                permitted: 0x20,
                effective: 0x30,
                bounding: 0x1ff_ffff_ffff,
                ambient: Some(0x40),
            })
        );
        assert_eq!(process.seccomp_mode(), Some(2));
        assert_eq!(process.no_new_privs(), Some(true));
        assert_eq!(process.oom_score(), Some(321));
        assert_eq!(process.oom_score_adj(), Some(-500));
        let expected_groups: Vec<Gid> = vec![
            "10".parse().unwrap(),
            "20".parse().unwrap(),
            "30".parse().unwrap(),
        ];
        assert_eq!(process.supplementary_groups(), Some(expected_groups));
        assert_eq!(process.thread_count(), Some(4));
        assert_eq!(
            process.cgroup_path().as_deref(),
            Some("/system.slice/demo.scope")
        );

        write(
            dir.path().join("cgroup"),
            "11:memory:/memory.slice/demo.scope\n",
        )
        .unwrap();
        assert_eq!(
            process.cgroup_path().as_deref(),
            Some("/memory.slice/demo.scope")
        );
    }
}
