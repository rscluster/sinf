#![cfg(feature = "system")]

use sinf::system::{ProcessesToUpdate, System, get_current_pid};

#[test]
fn process_security_and_cgroup_extensions_do_not_panic() {
    let Ok(mut system) = System::new() else {
        return;
    };
    let Ok(pid) = get_current_pid() else {
        return;
    };
    system.refresh_processes(ProcessesToUpdate::Some(&[pid]), false);
    let Some(process) = system.process(pid) else {
        return;
    };

    #[cfg(any(target_os = "linux", target_os = "android"))]
    {
        let limits = process.limits().expect("process limits");
        assert!(limits.max_open_files.is_some());
        let capabilities = process.capabilities().expect("process capabilities");
        let _ = (
            capabilities.inheritable,
            capabilities.permitted,
            capabilities.effective,
            capabilities.bounding,
            capabilities.ambient,
        );
        assert!(process.seccomp_mode().is_some());
        assert!(process.no_new_privs().is_some());
        assert!(process.oom_score().is_some());
        assert!(process.oom_score_adj().is_some());
        assert!(process.supplementary_groups().is_some());
        assert!(process.thread_count().is_some_and(|count| count >= 1));
        assert!(
            process
                .cgroup_path()
                .is_some_and(|path| path.starts_with('/'))
        );
        let _ = process.cgroup();
    }

    #[cfg(windows)]
    {
        assert!(process.limits().is_none());
        assert!(process.capabilities().is_none());
        assert!(process.seccomp_mode().is_none());
        assert!(process.no_new_privs().is_none());
        assert!(process.oom_score().is_none());
        assert!(process.oom_score_adj().is_none());
        assert!(
            process
                .supplementary_groups()
                .is_some_and(|groups| !groups.is_empty())
        );
        assert!(process.thread_count().is_some_and(|count| count >= 1));
        assert!(process.cgroup_path().is_none());
        assert!(process.cgroup().is_none());
    }

    #[cfg(not(any(target_os = "linux", target_os = "android", windows)))]
    {
        assert!(process.limits().is_none());
        assert!(process.capabilities().is_none());
        assert!(process.seccomp_mode().is_none());
        assert!(process.no_new_privs().is_none());
        assert!(process.oom_score().is_none());
        assert!(process.oom_score_adj().is_none());
        assert!(process.supplementary_groups().is_none());
        #[cfg(target_os = "macos")]
        assert!(process.thread_count().is_some_and(|count| count >= 1));
        #[cfg(not(target_os = "macos"))]
        assert!(process.thread_count().is_none());
        assert!(process.cgroup_path().is_none());
        assert!(process.cgroup().is_none());
    }
}

#[test]
fn system_cgroup_cpu_and_virtualization_extensions_do_not_panic() {
    let Ok(system) = System::new_all() else {
        return;
    };
    let _ = system.cgroup_details();

    let cpu = system.cpu_details();
    let _ = (
        &cpu.vendor_id,
        &cpu.model_name,
        &cpu.family,
        &cpu.model,
        &cpu.stepping,
        &cpu.microcode,
    );
    #[cfg(all(windows, any(target_arch = "x86", target_arch = "x86_64")))]
    {
        assert!(cpu.vendor_id.is_some());
        assert!(cpu.model_name.is_some());
        assert!(cpu.family.is_some());
        assert!(cpu.model.is_some());
        assert!(cpu.stepping.is_some());
        assert!(cpu.microcode.is_some());
    }
    #[cfg(target_os = "macos")]
    {
        assert!(cpu.vendor_id.is_some());
        assert!(cpu.model_name.is_some());
    }

    let virtualization = System::virtualization();
    let _ = (&virtualization.hypervisor, &virtualization.container);

    #[cfg(not(any(
        target_os = "linux",
        target_os = "android",
        target_os = "macos",
        windows
    )))]
    {
        assert_eq!(virtualization, Default::default());
    }
    #[cfg(target_os = "macos")]
    {
        // Hypervisor presence depends on whether the host is a VM; container
        // detection is not applicable on macOS.
        assert!(virtualization.container.is_none());
    }
    #[cfg(windows)]
    {
        // Firmware/CPUID evidence varies between bare metal and VMs; detection
        // must at least return without panicking.
        let _ = (&virtualization.hypervisor, &virtualization.container);
    }
}
