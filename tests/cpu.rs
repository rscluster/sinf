#![cfg(feature = "system")]

mod common;

// This test verifies that CPUs are not loaded by default.
#[test]
fn test_cpu() {
    let Some(mut s) = common::skip_unsupported(sinf::system::System::new()) else {
        return;
    };
    assert!(s.cpus().is_empty());

    s.refresh_cpu_all();
    assert!(!s.cpus().is_empty());

    let Some(s) = common::skip_unsupported(sinf::system::System::new_all()) else {
        return;
    };
    assert!(!s.cpus().is_empty());

    assert!(!s.cpus()[0].brand().chars().any(|c| c == '\0'));

    if !cfg!(target_os = "freebsd") {
        // This information is not currently retrieved on FreeBSD.
        assert!(s.cpus().iter().any(|c| !c.brand().is_empty()));
    }
    assert!(s.cpus().iter().any(|c| !c.vendor_id().is_empty()));
}

#[test]
fn test_physical_core_numbers() {
    if sinf::system::System::new().is_ok() {
        let count = sinf::system::System::physical_core_count();
        assert!(count.is_ok());
        assert!(count.unwrap() > 0);
    }
}

#[test]
fn test_too_rapid_cpu_refresh() {
    let Ok(mut s) = sinf::system::System::new() else {
        return;
    };
    assert!(s.cpus().is_empty());

    s.refresh_cpu_all();
    s.refresh_cpu_all();

    assert!(s.cpus().iter().any(|c| !c.usage().is_nan()));
}

#[test]
fn test_cpu_usage_publishes_bounded_deltas() {
    let Ok(mut s) = sinf::system::System::new() else {
        return;
    };
    s.refresh_cpu_all();
    std::thread::sleep(std::time::Duration::from_millis(250));
    s.refresh_cpu_all();

    assert!(s.global_cpu_usage().is_finite());
    assert!((0.0..=100.0).contains(&s.global_cpu_usage()));
    assert!(
        s.cpus()
            .iter()
            .all(|cpu| cpu.usage().is_finite() && (0.0..=100.0).contains(&cpu.usage()))
    );
}

#[cfg(any(target_os = "linux", target_os = "android"))]
#[test]
fn test_cpu_min_interval_override() {
    use sinf::system::{CpuRefreshKind, RefreshKind, System};
    use std::time::{Duration, Instant};

    let Ok(mut s) =
        System::new_with_specifics(RefreshKind::nothing().with_cpu(CpuRefreshKind::everything()))
    else {
        return;
    };
    let start = Instant::now();
    while start.elapsed() < Duration::from_millis(60) {
        std::hint::black_box(0u64.wrapping_add(1));
    }
    s.refresh_cpu_specifics(
        CpuRefreshKind::nothing()
            .with_usage()
            .with_min_interval(Duration::from_millis(10)),
    );
    assert!(
        s.global_cpu_usage() > 0.0,
        "with_min_interval(10 ms) should publish a sample after 60 ms of busy work"
    );
}

#[cfg(target_os = "macos")]
#[test]
fn test_cpu_min_interval_override_macos() {
    use sinf::system::{CpuRefreshKind, RefreshKind, System};
    use std::time::{Duration, Instant};

    let Ok(mut s) =
        System::new_with_specifics(RefreshKind::nothing().with_cpu(CpuRefreshKind::everything()))
    else {
        return;
    };
    let start = Instant::now();
    while start.elapsed() < Duration::from_millis(60) {
        std::hint::black_box(0u64.wrapping_add(1));
    }
    s.refresh_cpu_specifics(
        CpuRefreshKind::nothing()
            .with_usage()
            .with_min_interval(Duration::from_millis(10)),
    );
    assert!(
        s.global_cpu_usage() > 0.0,
        "with_min_interval(10 ms) should publish a sample after 60 ms of busy work"
    );
}

#[cfg(target_os = "macos")]
#[test]
fn test_process_cpu_min_interval_override_macos() {
    use sinf::system::{CpuRefreshKind, Pid, ProcessRefreshKind, ProcessesToUpdate, System};

    let Ok(mut s) = System::new() else { return };
    s.refresh_cpu_specifics(
        CpuRefreshKind::nothing()
            .with_usage()
            .with_min_interval(std::time::Duration::from_millis(10)),
    );
    let mut child = match std::process::Command::new("yes")
        .stdout(std::process::Stdio::null())
        .spawn()
    {
        Ok(child) => child,
        Err(_) => return,
    };
    let pid = Pid::from_u32(child.id() as _);
    s.refresh_processes_specifics(
        ProcessesToUpdate::Some(&[pid]),
        false,
        ProcessRefreshKind::nothing().with_cpu(),
    );
    std::thread::sleep(std::time::Duration::from_millis(80));
    s.refresh_processes_specifics(
        ProcessesToUpdate::Some(&[pid]),
        false,
        ProcessRefreshKind::nothing().with_cpu(),
    );
    let usage = s.process(pid).map(|process| process.cpu_usage());
    let _ = child.kill();
    let _ = child.wait();
    assert!(usage.is_some_and(|usage| usage > 0.0));
}
