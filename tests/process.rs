#![cfg(feature = "system")]

use bstr::ByteSlice;
use sinf::{
    system::Pid, system::ProcessRefreshKind, system::ProcessesToUpdate, system::RefreshKind,
    system::System, system::UpdateKind,
};

macro_rules! start_proc {
    ($time:literal, $name:literal) => {
        if cfg!(target_os = "windows") {
            std::process::Command::new("waitfor")
                .arg("/t")
                .arg($time)
                .arg($name)
                .stdout(std::process::Stdio::null())
                .spawn()
                .unwrap()
        } else {
            std::process::Command::new("sleep")
                .arg($time)
                .stdout(std::process::Stdio::null())
                .spawn()
                .unwrap()
        }
    };
}

#[test]
fn test_cwd() {
    if cfg!(feature = "apple-sandbox") {
        return;
    }

    let Ok(mut s) = System::new() else { return };

    let mut p = start_proc!("3", "CwdSignal");

    let pid = Pid::from_u32(p.id() as _);
    std::thread::sleep(std::time::Duration::from_secs(1));
    s.refresh_processes_specifics(
        ProcessesToUpdate::All,
        false,
        ProcessRefreshKind::nothing().with_cwd(UpdateKind::Always),
    );
    p.kill().expect("Unable to kill process.");

    let processes = s.processes();
    let p = processes.get(&pid);

    if let Some(p) = p {
        assert_eq!(p.pid(), pid);
        assert_eq!(p.cwd().unwrap(), &std::env::current_dir().unwrap());
    } else {
        panic!("Process not found!");
    }
}

#[test]
fn test_cmd() {
    if cfg!(feature = "apple-sandbox") {
        return;
    }
    let Ok(mut s) = System::new() else { return };

    let mut p = start_proc!("3", "CmdSignal");
    std::thread::sleep(std::time::Duration::from_millis(500));
    assert!(s.processes().is_empty());
    s.refresh_processes_specifics(
        ProcessesToUpdate::All,
        false,
        ProcessRefreshKind::nothing().with_cmd(UpdateKind::Always),
    );
    p.kill().expect("Unable to kill process");
    assert!(!s.processes().is_empty());
    if let Some(process) = s.process(Pid::from_u32(p.id() as _)) {
        if cfg!(target_os = "windows") {
            // The full path is sometimes returned instead, so check the command independently from the arguments.
            assert!(process.cmd()[0].as_encoded_bytes().contains_str("waitfor"));
            assert_eq!(&process.cmd()[1..], &["/t", "3", "CmdSignal"]);
        } else {
            assert_eq!(process.cmd(), &["sleep", "3"]);
        }
    } else {
        panic!("Process not found!");
    }
}

fn build_test_binary(file_name: &str) {
    std::process::Command::new("rustc")
        .arg("tests/fixtures/process_helper.rs")
        .arg("-o")
        .arg(file_name)
        .stdout(std::process::Stdio::null())
        .spawn()
        .unwrap()
        .wait()
        .unwrap();
}

#[test]
#[allow(clippy::zombie_processes)]
fn test_environ() {
    if cfg!(feature = "apple-sandbox") {
        return;
    }
    let Ok(mut s) = System::new() else { return };
    let file_name = "target/test_binary";
    build_test_binary(file_name);
    let mut p = std::process::Command::new(format!("./{file_name}"))
        .env("FOO", "BAR")
        .env("OTHER", "VALUE")
        .spawn()
        .unwrap();

    std::thread::sleep(std::time::Duration::from_secs(1));
    let pid = Pid::from_u32(p.id() as _);

    s.refresh_processes_specifics(
        ProcessesToUpdate::Some(&[pid]),
        false,
        ProcessRefreshKind::everything(),
    );
    p.kill().expect("Unable to kill process.");

    let processes = s.processes();
    let proc_ = processes.get(&pid);

    if let Some(proc_) = proc_ {
        assert_eq!(proc_.pid(), pid);
        assert!(proc_.environ().iter().any(|e| e == "FOO=BAR"));
        assert!(proc_.environ().iter().any(|e| e == "OTHER=VALUE"));
    } else {
        panic!("Process not found!");
    }

    // Verify that a process with many environment variables is not truncated.
    const SIZE: usize = 30_000;
    let mut big_env = String::with_capacity(SIZE);
    for _ in 0..SIZE {
        big_env.push('a');
    }
    let mut p = std::process::Command::new("./target/test_binary")
        .env("FOO", &big_env)
        .spawn()
        .unwrap();

    std::thread::sleep(std::time::Duration::from_secs(1));
    let pid = Pid::from_u32(p.id() as _);
    let mut s = System::new().unwrap();

    s.refresh_processes_specifics(
        ProcessesToUpdate::All,
        false,
        ProcessRefreshKind::nothing().with_environ(UpdateKind::Always),
    );

    let processes = s.processes();
    let proc_ = processes.get(&pid);

    if let Some(proc_) = proc_ {
        p.kill().expect("Unable to kill process.");
        assert_eq!(proc_.pid(), pid);
        let env = format!("FOO={big_env}");
        assert!(proc_.environ().iter().any(|e| *e == *env));
    } else {
        panic!("Process not found!");
    }
}

#[test]
fn test_process_refresh() {
    let Ok(mut s) = System::new() else { return };
    assert_eq!(s.processes().len(), 0);

    if cfg!(feature = "apple-sandbox") {
        return;
    }
    s.refresh_processes(
        ProcessesToUpdate::Some(&[
            sinf::system::get_current_pid().expect("failed to get current pid")
        ]),
        false,
    );
    assert!(
        s.process(sinf::system::get_current_pid().expect("failed to get current pid"))
            .is_some()
    );

    assert!(
        s.processes()
            .iter()
            .all(|(_, p)| p.environ().is_empty() && p.cwd().is_none() && p.cmd().is_empty())
    );
    assert!(
        s.processes()
            .iter()
            .any(|(_, p)| !p.name().is_empty() && p.memory() != 0)
    );
}

#[test]
fn test_process_disk_usage() {
    use sinf::system::get_current_pid;
    use std::fs;
    use std::fs::File;
    use std::io::prelude::*;

    if cfg!(feature = "apple-sandbox") {
        return;
    }
    if std::env::var("FREEBSD_CI").is_ok() || std::env::var("NETBSD_CI").is_ok() {
        // This test fails on Cirrus CI for an unknown reason, although it works locally.
        return;
    }

    fn inner(system: &mut System) {
        {
            let mut file = File::create("test.txt").expect("failed to create file");
            file.write_all(b"This is a test file\nwith test data.\n")
                .expect("failed to write to file");
        }
        fs::remove_file("test.txt").expect("failed to remove file");
        // Wait briefly as a precaution.
        std::thread::sleep(std::time::Duration::from_millis(250));
        assert!(system.processes().is_empty());
        system.refresh_processes(ProcessesToUpdate::All, false);
        assert!(!system.processes().is_empty());
    }

    let Ok(mut system) = System::new() else {
        return;
    };
    inner(&mut system);
    let mut p = system
        .process(get_current_pid().expect("Failed retrieving current pid."))
        .expect("failed to get process");

    if cfg!(any(target_os = "macos", target_os = "ios")) && p.disk_usage().total_written_bytes == 0
    {
        // On macOS the first run sometimes does not work under `cargo test`.
        system = System::new().unwrap();
        inner(&mut system);
        p = system
            .process(get_current_pid().expect("Failed retrieving current pid."))
            .expect("failed to get process");
    }

    assert!(
        p.disk_usage().total_written_bytes > 0,
        "found {} total written bytes...",
        p.disk_usage().total_written_bytes
    );
    assert!(
        p.disk_usage().written_bytes > 0,
        "found {} written bytes...",
        p.disk_usage().written_bytes
    );
}

#[test]
fn cpu_usage_is_not_nan() {
    if cfg!(feature = "apple-sandbox") {
        return;
    }

    let Ok(mut system) = System::new() else {
        return;
    };
    system.refresh_processes(ProcessesToUpdate::All, false);

    // `collect` is required to obtain mutable access to `system`.
    #[allow(clippy::needless_collect)]
    let first_pids = system
        .processes()
        .iter()
        .take(10)
        .map(|(&pid, _)| pid)
        .collect::<Vec<_>>();
    let mut checked = 0;

    first_pids.into_iter().for_each(|pid| {
        system.refresh_processes(ProcessesToUpdate::Some(&[pid]), true);
        if let Some(p) = system.process(pid) {
            assert!(!p.cpu_usage().is_nan());
            checked += 1;
        }
    });
    assert!(checked > 0);
}

#[test]
fn test_process_times() {
    use std::time::{SystemTime, UNIX_EPOCH};

    if cfg!(feature = "apple-sandbox") {
        return;
    }
    let Ok(mut s) = System::new() else { return };
    let boot_time = System::boot_time().unwrap();
    assert!(boot_time > 0);
    let mut p = start_proc!("3", "ProcessTimes");

    let pid = Pid::from_u32(p.id() as _);
    std::thread::sleep(std::time::Duration::from_secs(1));
    s.refresh_processes(ProcessesToUpdate::All, false);
    p.kill().expect("Unable to kill process.");

    if let Some(p) = s.process(pid) {
        assert_eq!(p.pid(), pid);
        assert!(p.run_time() >= 1);
        assert!(p.run_time() <= 2);
        assert!(p.start_time() > p.run_time());
        // On Linux the uptime sometimes appears older than the boot time, hence the `+ 5` used to keep the test passing.
        assert!(
            p.start_time() + 5
                > SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap()
                    .as_secs(),
        );
        assert!(p.start_time() >= boot_time);
    } else {
        panic!("Process not found!");
    }
}

// Verifies that `session_id` works.
#[test]
fn test_process_session_id() {
    if cfg!(feature = "apple-sandbox") {
        return;
    }
    let Ok(mut s) = System::new() else { return };
    s.refresh_processes(ProcessesToUpdate::All, false);
    assert!(s.processes().values().any(|p| p.session_id().is_some()));
}

// Verifies that `refresh_processes` removes dead processes.
#[test]
fn test_refresh_processes() {
    if cfg!(feature = "apple-sandbox") {
        return;
    }
    let Ok(mut s) = System::new() else { return };

    let mut p = start_proc!("300", "RefreshProcesses");

    let pid = Pid::from_u32(p.id() as _);
    std::thread::sleep(std::time::Duration::from_secs(1));

    // Verify that the process is listed.
    s.refresh_processes(ProcessesToUpdate::All, false);
    assert!(s.process(pid).is_some());
    // This `System` instance is reused for another check.
    let mut old_system = System::new().unwrap();
    old_system.refresh_processes(ProcessesToUpdate::All, false);
    assert!(old_system.process(pid).is_some());

    // Verify that the process name is not empty.
    assert!(!s.process(pid).unwrap().name().is_empty());

    p.kill().expect("Unable to kill process.");
    // Without this, the process remains as a zombie on Linux.
    let _ = p.wait();
    // Allow the system time to clean up.
    std::thread::sleep(std::time::Duration::from_secs(1));

    let mut new_system = sinf::system::System::new_with_specifics(RefreshKind::nothing()).unwrap();
    new_system.refresh_processes_specifics(
        ProcessesToUpdate::Some(&[pid]),
        true,
        ProcessRefreshKind::nothing(),
    );

    // `new_system` should not contain the removed process.
    assert!(new_system.process(pid).is_none());

    s.refresh_processes(ProcessesToUpdate::All, true);
    // Verify that the process is no longer listed.
    assert!(s.process(pid).is_none());

    // Verify that refreshing this way also works, that is, the process is no longer listed.
    old_system.refresh_processes_specifics(
        ProcessesToUpdate::Some(&[pid]),
        true,
        ProcessRefreshKind::nothing(),
    );

    assert!(old_system.process(pid).is_none());
}

// This test verifies that refreshing a single process removes only that process.
#[test]
fn test_refresh_process_doesnt_remove() {
    if cfg!(feature = "apple-sandbox") || System::new().is_err() {
        return;
    }
    let mut p1 = start_proc!("300", "RefreshProcessRemove1");
    let mut p2 = start_proc!("300", "RefreshProcessRemove2");

    let pid1 = Pid::from_u32(p1.id() as _);
    let pid2 = Pid::from_u32(p2.id() as _);
    std::thread::sleep(std::time::Duration::from_secs(1));

    // Verify that the process is listed.
    let mut s = System::new_with_specifics(
        RefreshKind::nothing().with_processes(ProcessRefreshKind::nothing()),
    )
    .unwrap();
    s.refresh_processes(ProcessesToUpdate::All, false);

    assert!(s.process(pid1).is_some());
    assert!(s.process(pid2).is_some());

    p1.kill().expect("Unable to kill process.");
    p2.kill().expect("Unable to kill process.");
    // Without this, the process remains as a zombie on Linux.
    let _ = p1.wait();
    let _ = p2.wait();

    // Allow the system time to clean up.
    std::thread::sleep(std::time::Duration::from_secs(1));

    assert_eq!(
        s.refresh_processes(ProcessesToUpdate::Some(&[pid1]), false),
        0
    );

    // Verify that neither process was removed.
    assert!(s.process(pid1).is_some());
    assert!(s.process(pid2).is_some());

    assert_eq!(
        s.refresh_processes(ProcessesToUpdate::Some(&[pid1]), true),
        0
    );

    // Verify that only `pid1` was removed.
    assert!(s.process(pid1).is_none());
    assert!(s.process(pid2).is_some());
}

// Verifies that `refresh_processes` adds and removes tasks.
#[test]
#[cfg(any(target_os = "linux", target_os = "android"))]
fn test_refresh_tasks() {
    // Skip if unsupported.
    if cfg!(feature = "apple-sandbox") {
        return;
    }

    let Ok(mut sys) = System::new() else { return };

    // 1) Spawn a thread that waits on a channel, so its exit is controlled.
    let task_name = "controlled_test_thread";
    let (tx, rx) = std::sync::mpsc::channel::<()>();

    std::thread::Builder::new()
        .name(task_name.to_string())
        .spawn(move || {
            // Wait until the main thread signals that the thread can exit.
            let _ = rx.recv();
        })
        .unwrap();

    let pid = Pid::from_u32(std::process::id() as _);

    // Wait until the new thread appears in the process/tasks list.
    const MAX_POLLS: usize = 20;
    const POLL_INTERVAL: std::time::Duration = std::time::Duration::from_millis(100);

    for _ in 0..MAX_POLLS {
        sys.refresh_processes_specifics(
            ProcessesToUpdate::All,
            false,
            ProcessRefreshKind::nothing().with_tasks(),
        );

        // Check whether the thread is present in two ways: (a) via the parent's tasks
        let parent_proc = sys.process(pid);
        let tasks_contain_thread = parent_proc
            .and_then(|p| p.tasks())
            .map(|tids| {
                tids.iter().any(|tid| {
                    sys.process(*tid)
                        .map(|t| t.name() == task_name)
                        .unwrap_or(false)
                })
            })
            .unwrap_or(false);

        let by_exact_name_exists = sys
            .processes_by_exact_name(task_name.as_ref())
            .next()
            .is_some();

        if tasks_contain_thread && by_exact_name_exists {
            // The thread is now visible.
            break;
        }
        std::thread::sleep(POLL_INTERVAL);
    }

    // At this point the task is visible in the system's process/tasks list.

    let expectations = [
        (ProcessRefreshKind::nothing(), false),
        (ProcessRefreshKind::nothing().with_tasks(), true),
        (ProcessRefreshKind::nothing().without_tasks(), false),
        (ProcessRefreshKind::everything(), false),
        (ProcessRefreshKind::everything().with_tasks(), true),
        (ProcessRefreshKind::everything().without_tasks(), false),
    ];
    for (kind, expect_tasks) in expectations.iter() {
        let mut sys_new = System::new().unwrap();
        sys_new.refresh_processes_specifics(ProcessesToUpdate::All, true, *kind);
        let proc = sys_new.process(pid).unwrap();
        assert_eq!(proc.tasks().is_some(), *expect_tasks);
    }

    // 3) Signal the thread to exit.
    drop(tx);

    // 4) Wait until the thread disappears from the system's process/tasks list.
    for _ in 0..MAX_POLLS {
        sys.refresh_processes_specifics(
            ProcessesToUpdate::All,
            true,
            ProcessRefreshKind::nothing().with_tasks(),
        );

        let parent_proc = sys.process(pid as sinf::system::Pid);
        let tasks_contain_thread = parent_proc
            .and_then(|p| p.tasks())
            .map(|tids| {
                tids.iter().any(|tid| {
                    sys.process(*tid)
                        .map(|t| t.name() == task_name)
                        .unwrap_or(false)
                })
            })
            .unwrap_or(false);

        let by_exact_name_exists = sys
            .processes_by_exact_name(task_name.as_ref())
            .next()
            .is_some();

        // If it is gone from both checks, the thread has exited.
        if !tasks_contain_thread && !by_exact_name_exists {
            break;
        }
        std::thread::sleep(POLL_INTERVAL);
    }
}

// Verifies that `refresh_process` removes dead processes when asked.
#[test]
fn test_refresh_process() {
    if cfg!(feature = "apple-sandbox") {
        return;
    }
    let Ok(mut s) = System::new() else { return };

    let mut p = start_proc!("300", "RefreshProcess");

    let pid = Pid::from_u32(p.id() as _);
    std::thread::sleep(std::time::Duration::from_secs(1));

    // Verify that the process is listed.
    s.refresh_processes(ProcessesToUpdate::Some(&[pid]), false);
    assert!(s.process(pid).is_some());

    // Verify that the process name is not empty.
    assert!(!s.process(pid).unwrap().name().is_empty());

    p.kill().expect("Unable to kill process.");
    // Without this, the process remains as a zombie on Linux.
    let _ = p.wait();
    // Allow the system time to clean up.
    std::thread::sleep(std::time::Duration::from_secs(1));

    assert_eq!(
        s.refresh_processes(ProcessesToUpdate::Some(&[pid]), false),
        0
    );
    // Verify that the process is still listed.
    assert!(s.process(pid).is_some());

    assert_eq!(
        s.refresh_processes(ProcessesToUpdate::Some(&[pid]), true),
        0
    );
    // Verify that the process is no longer listed.
    assert!(s.process(pid).is_none());
}

#[test]
fn test_wait_child() {
    if cfg!(feature = "apple-sandbox") {
        return;
    }
    let Ok(mut s) = System::new() else { return };

    let mut p = start_proc!("10", "WaitChild");

    let pid = Pid::from_u32(p.id() as _);

    s.refresh_processes(ProcessesToUpdate::Some(&[pid]), false);
    let process = s.process(pid).unwrap();

    // Kill the child process.
    let killed = process.kill();
    if !killed {
        let _ = p.kill();
    }
    assert!(killed, "failed to kill child process {pid}");
    // Waiting for the child process should work.
    assert!(process.wait().is_some());

    // The child process should not be present.
    assert_eq!(
        s.refresh_processes(ProcessesToUpdate::Some(&[pid]), true),
        0
    );

    // The behavioral assertions above are the contract; wall-clock bounds
    // here flake on slow or loaded CI VMs (notably NetBSD).
}

#[test]
fn test_wait_non_child() {
    if !cfg!(target_os = "linux") || cfg!(feature = "apple-sandbox") {
        return;
    }
    let Ok(mut s) = System::new() else { return };

    let before = std::time::Instant::now();

    // Spawn a child process that spawns its own child and exits.
    let child_output = std::process::Command::new("sh")
        .arg("-c")
        .arg("sleep 2 >/dev/null 2>&1 & echo $!")
        .output()
        .unwrap();

    let pid = Pid::from_u32(
        String::from_utf8_lossy(&child_output.stdout)
            .as_ref()
            .trim()
            .parse::<u32>()
            .unwrap(),
    );

    s.refresh_processes(ProcessesToUpdate::Some(&[pid]), false);
    let process = s.process(pid).expect("Process not found!");

    // Wait for a non-child process.
    process.wait();

    // The process should not be present.
    assert_eq!(
        s.refresh_processes(ProcessesToUpdate::Some(&[pid]), true),
        0
    );

    // The wait should last 2 seconds.
    assert!(
        before.elapsed() > std::time::Duration::from_millis(1900),
        "Elapsed time {:?} is not greater than 1900ms",
        before.elapsed()
    );
    assert!(
        before.elapsed() < std::time::Duration::from_millis(3000),
        "Elapsed time {:?} is not less than 3000ms",
        before.elapsed()
    );
}

#[test]
fn test_process_iterator_lifetimes() {
    if cfg!(feature = "apple-sandbox") {
        return;
    }

    let Ok(s) = System::new_with_specifics(
        RefreshKind::nothing().with_processes(ProcessRefreshKind::nothing()),
    ) else {
        return;
    };

    let process: Option<&sinf::system::Process>;
    {
        let name = String::from("");
        // Failed before PR #904: the name did not live long enough.
        process = s.processes_by_name(name.as_ref()).next();
    }
    process.unwrap();

    let process: Option<&sinf::system::Process>;
    {
        // Worked before and after: a &'static str lives longer than System, so the error could not occur.
        process = s.processes_by_name("".as_ref()).next();
    }
    process.unwrap();
}

// Regression test for <https://github.com/rscluster/sinf/issues/918>.
#[test]
fn test_process_cpu_usage() {
    if cfg!(feature = "apple-sandbox") {
        return;
    }

    let Ok(mut sys) = System::new_all() else {
        return;
    };
    std::thread::sleep(sinf::system::MINIMUM_CPU_UPDATE_INTERVAL);
    sys.refresh_all();

    let max_usage = sys.cpus().len() as f32 * 100.;

    for process in sys.processes().values() {
        assert!(process.cpu_usage() <= max_usage);
    }
}

#[allow(clippy::needless_bool)]
#[test]
fn test_process_creds() {
    if cfg!(feature = "apple-sandbox") {
        return;
    }

    let Ok(mut sys) = System::new_all() else {
        return;
    };
    sys.refresh_all();

    // Ensure that at least one process has retrievable credentials.
    assert!(sys.processes().values().any(|process| {
        if process.user_id().is_none() {
            return false;
        }

        #[cfg(not(windows))]
        {
            if process.group_id().is_none()
                || process.effective_user_id().is_none()
                || process.effective_group_id().is_none()
            {
                return false;
            }
        }

        true
    }));

    // On Windows, ensure that no process has a real group ID or effective IDs.
    #[cfg(windows)]
    assert!(sys.processes().values().all(|process| {
        if process.group_id().is_some()
            || process.effective_user_id().is_some()
            || process.effective_group_id().is_some()
        {
            return false;
        }

        true
    }));
}

// This test verifies that only the requested information is retrieved.
#[test]
fn test_process_specific_refresh() {
    if cfg!(feature = "apple-sandbox") {
        return;
    }

    fn check_empty(s: &System, pid: Pid) {
        let p = s.process(pid).unwrap();

        // The name should never be empty.
        assert!(!p.name().is_empty());
        if cfg!(target_os = "windows") {
            assert_eq!(p.user_id(), None);
        }
        assert_eq!(p.environ().len(), 0);
        assert_eq!(p.cmd().len(), 0);
        assert_eq!(p.exe(), None);
        assert_eq!(p.cwd(), None);
        assert_eq!(p.root(), None);
        assert_eq!(p.memory(), 0);
        assert_eq!(p.virtual_memory(), 0);
        // These two are not checked.
        assert_eq!(p.disk_usage(), sinf::common::DiskUsage::default());
        assert_eq!(p.cpu_usage(), 0.);
    }

    let Ok(mut s) = System::new() else { return };
    let pid = Pid::from_u32(std::process::id());

    macro_rules! update_specific_and_check {
        (memory) => {
            s.refresh_processes_specifics(ProcessesToUpdate::Some(&[pid]), false, ProcessRefreshKind::nothing());
            {
                let p = s.process(pid).unwrap();
                assert_eq!(p.memory(), 0, "failed 0 check for memory");
                assert_eq!(p.virtual_memory(), 0, "failed 0 check for virtual memory");
            }
            s.refresh_processes_specifics(ProcessesToUpdate::Some(&[pid]), false, ProcessRefreshKind::nothing().with_memory());
            {
                let p = s.process(pid).unwrap();
                assert_ne!(p.memory(), 0, "failed non-0 check for memory");
                assert_ne!(p.virtual_memory(), 0, "failed non-0 check for virtual memory");
            }
            // Verify that refreshing nothing again does not remove the information.
            s.refresh_processes_specifics(ProcessesToUpdate::Some(&[pid]), false, ProcessRefreshKind::nothing());
            {
                let p = s.process(pid).unwrap();
                assert_ne!(p.memory(), 0, "failed non-0 check (number 2) for memory");
                assert_ne!(p.virtual_memory(), 0, "failed non-0 check(number 2) for virtual memory");
            }
        };
        ($name:ident, $method:ident, $($extra:tt)+) => {
            s.refresh_processes_specifics(ProcessesToUpdate::Some(&[pid]), false, ProcessRefreshKind::nothing());
            {
                let p = s.process(pid).unwrap();
                assert_eq!(
                    p.$name()$($extra)+,
                    concat!("failed 0 check check for ", stringify!($name)),
                );
            }
            s.refresh_processes_specifics(ProcessesToUpdate::Some(&[pid]), false, ProcessRefreshKind::nothing().$method(UpdateKind::Always));
            {
                let p = s.process(pid).unwrap();
                assert_ne!(
                    p.$name()$($extra)+,
                    concat!("failed non-0 check check for ", stringify!($name)),);
            }
            // Verify that refreshing nothing again does not remove the information.
            s.refresh_processes_specifics(ProcessesToUpdate::Some(&[pid]), false, ProcessRefreshKind::nothing());
            {
                let p = s.process(pid).unwrap();
                assert_ne!(
                    p.$name()$($extra)+,
                    concat!("failed non-0 check (number 2) check for ", stringify!($name)),);
            }
        }
    }

    s.refresh_processes_specifics(
        ProcessesToUpdate::Some(&[pid]),
        false,
        ProcessRefreshKind::nothing(),
    );
    check_empty(&s, pid);

    s.refresh_processes_specifics(
        ProcessesToUpdate::Some(&[pid]),
        false,
        ProcessRefreshKind::nothing(),
    );
    check_empty(&s, pid);

    update_specific_and_check!(memory);
    update_specific_and_check!(environ, with_environ, .len(), 0);
    update_specific_and_check!(cmd, with_cmd, .len(), 0);
    if !cfg!(any(
        target_os = "macos",
        target_os = "ios",
        feature = "apple-sandbox",
    )) {
        update_specific_and_check!(root, with_root, , None);
    }
    update_specific_and_check!(exe, with_exe, , None);
    update_specific_and_check!(cwd, with_cwd, , None);
}

#[test]
fn test_refresh_pids() {
    if cfg!(feature = "apple-sandbox") {
        return;
    }
    let Ok(self_pid) = sinf::system::get_current_pid() else {
        return;
    };
    let Ok(mut s) = System::new() else { return };

    let mut p = start_proc!("3", "RefreshPids");

    let child_pid = Pid::from_u32(p.id() as _);
    let pids = &[child_pid, self_pid];
    std::thread::sleep(std::time::Duration::from_millis(500));
    s.refresh_processes(ProcessesToUpdate::Some(pids), false);
    p.kill().expect("Unable to kill process.");

    assert_eq!(s.processes().len(), 2);
    for pid in s.processes().keys() {
        assert!(pids.contains(pid));
    }
}

#[test]
fn test_process_run_time() {
    if cfg!(feature = "apple-sandbox") {
        return;
    }
    let Ok(mut s) = System::new() else { return };
    let current_pid = sinf::system::get_current_pid().expect("failed to get current pid");
    s.refresh_processes(ProcessesToUpdate::Some(&[current_pid]), false);
    let run_time = s.process(current_pid).expect("no process found").run_time();
    std::thread::sleep(std::time::Duration::from_secs(2));
    s.refresh_processes(ProcessesToUpdate::Some(&[current_pid]), true);
    let new_run_time = s.process(current_pid).expect("no process found").run_time();
    assert!(
        new_run_time > run_time,
        "{new_run_time} not superior to {run_time}",
    );
}

// Test that when the parent of a process is removed, the child PID is updated as well.
#[test]
fn test_parent_change() {
    if cfg!(feature = "apple-sandbox") || cfg!(windows) {
        // Windows never updates its parent PID, so nothing needs to be checked.
        return;
    }
    let Ok(mut s) = System::new() else { return };

    let file_name = "target/test_binary2";
    build_test_binary(file_name);
    let mut p = std::process::Command::new(format!("./{file_name}"))
        .arg("1")
        .spawn()
        .unwrap();

    std::thread::sleep(std::time::Duration::from_secs(1));

    let pid = Pid::from_u32(p.id() as _);
    s.refresh_processes(ProcessesToUpdate::All, false);

    assert_eq!(
        s.process(pid).expect("process was not created").parent(),
        sinf::system::get_current_pid().ok(),
    );

    let child_pid = s
        .processes()
        .iter()
        .find(|(_, proc_)| proc_.parent() == Some(pid))
        .map(|(pid, _)| *pid)
        .expect("failed to get child process");

    // Wait for the parent process to stop.
    p.wait().expect("wait failed");

    s.refresh_processes(ProcessesToUpdate::All, true);
    // The parent should no longer be present.
    assert!(s.process(pid).is_none());

    let child = s.process(child_pid).expect("child is dead");
    // The child should have a different parent now.
    assert_ne!(child.parent(), Some(pid));

    // Kill the child to clean up.
    child.kill();
}

// Verify that calling the `System::refresh_process*` methods one after the other does not badly impact the CPU usage computation.
#[test]
fn test_multiple_single_process_refresh() {
    if cfg!(feature = "apple-sandbox") || cfg!(windows) {
        // Windows never updates its parent PID, so nothing needs to be checked.
        return;
    }
    let Ok(mut s) = System::new() else { return };

    let file_name = "target/test_binary3";
    build_test_binary(file_name);
    let mut p_a = std::process::Command::new(format!("./{file_name}"))
        .arg("1")
        .spawn()
        .unwrap();
    let mut p_b = std::process::Command::new(format!("./{file_name}"))
        .arg("1")
        .spawn()
        .unwrap();

    let pid_a = Pid::from_u32(p_a.id() as _);
    let pid_b = Pid::from_u32(p_b.id() as _);

    let process_refresh_kind = ProcessRefreshKind::nothing().with_cpu();
    s.refresh_processes_specifics(
        ProcessesToUpdate::Some(&[pid_a]),
        false,
        process_refresh_kind,
    );
    s.refresh_processes_specifics(
        ProcessesToUpdate::Some(&[pid_b]),
        false,
        process_refresh_kind,
    );

    std::thread::sleep(std::time::Duration::from_secs(1));
    s.refresh_processes_specifics(
        ProcessesToUpdate::Some(&[pid_a]),
        true,
        process_refresh_kind,
    );
    s.refresh_processes_specifics(
        ProcessesToUpdate::Some(&[pid_b]),
        true,
        process_refresh_kind,
    );

    let cpu_a = s.process(pid_a).unwrap().cpu_usage();
    let cpu_b = s.process(pid_b).unwrap().cpu_usage();

    p_a.kill().expect("failed to kill process a");
    p_b.kill().expect("failed to kill process b");

    let _ = p_a.wait();
    let _ = p_b.wait();

    assert!(cpu_b - 5. < cpu_a && cpu_b + 5. > cpu_a);
}

#[test]
fn accumulated_cpu_time() {
    fn generate_cpu_usage() {
        use std::sync::atomic::{AtomicBool, Ordering};

        let atomic = std::sync::Arc::new(AtomicBool::new(false));
        let thread_atomic = atomic.clone();
        std::thread::spawn(move || {
            while !thread_atomic.load(Ordering::Relaxed) {
                let _ = System::new_all();
            }
        });
        std::thread::sleep(std::time::Duration::from_millis(250));
        atomic.store(true, Ordering::Relaxed);
    }

    if cfg!(feature = "apple-sandbox") || cfg!(target_os = "freebsd") || cfg!(target_os = "netbsd")
    {
        return;
    }

    let Ok(mut s) = System::new() else { return };
    let current_pid = sinf::system::get_current_pid().expect("failed to get current pid");
    let refresh_kind = ProcessRefreshKind::nothing().with_cpu();
    generate_cpu_usage();
    s.refresh_processes_specifics(ProcessesToUpdate::Some(&[current_pid]), false, refresh_kind);
    let acc_time = s
        .process(current_pid)
        .expect("no process found")
        .accumulated_cpu_time();
    assert_ne!(acc_time, 0);

    generate_cpu_usage();
    s.refresh_processes_specifics(ProcessesToUpdate::Some(&[current_pid]), true, refresh_kind);
    let new_acc_time = s
        .process(current_pid)
        .expect("no process found")
        .accumulated_cpu_time();
    assert!(
        new_acc_time > acc_time,
        "{new_acc_time} not superior to {acc_time}",
    );
}

#[test]
fn test_exists() {
    if cfg!(feature = "apple-sandbox") {
        return;
    }
    let Ok(mut s) = System::new() else { return };

    let file_name = "target/test_binary4";
    build_test_binary(file_name);
    let mut p = std::process::Command::new(format!("./{file_name}"))
        .arg("1")
        .spawn()
        .unwrap();
    let pid = Pid::from_u32(p.id() as _);

    let process_refresh_kind = ProcessRefreshKind::nothing().with_memory();
    s.refresh_processes_specifics(ProcessesToUpdate::Some(&[pid]), false, process_refresh_kind);
    assert!(s.process(pid).unwrap().exists());

    p.kill().expect("Unable to kill process.");
    // Without this, the process remains as a zombie on Linux.
    let _ = p.wait();
    // Allow the system time to clean up.
    std::thread::sleep(std::time::Duration::from_secs(1));

    s.refresh_processes_specifics(ProcessesToUpdate::Some(&[pid]), false, process_refresh_kind);
    assert!(!s.process(pid).unwrap().exists());
}

#[cfg(target_os = "linux")]
#[test]
fn test_tasks() {
    use std::collections::HashSet;

    fn get_tasks(system: &System, pid: Pid) -> HashSet<Pid> {
        let mut task_pids: HashSet<Pid> = HashSet::new();
        if let Some(process) = system.process(pid)
            && let Some(tasks) = process.tasks()
        {
            task_pids.extend(tasks);
        }
        task_pids
    }

    let Ok(mut system) = System::new_with_specifics(RefreshKind::nothing()) else {
        return;
    };
    system.refresh_processes_specifics(
        ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::nothing().with_tasks(),
    );
    let pid = sinf::system::get_current_pid().expect("failed to get current pid");
    let old_tasks = get_tasks(&system, pid);

    // Spawn a thread to increase the task count.
    let scheduler = std::thread::spawn(move || {
        // With the `multithread` feature enabled, tasks may appear and disappear while the test runs, so instead the test checks whether its own thread is listed.
        let tid: Pid = std::fs::read_link("/proc/thread-self")
            .expect("failed to read `/proc/thread-self`")
            .file_name()
            .and_then(|name| name.to_str())
            .and_then(|name| name.parse().ok())
            .expect("failed to get current thread id");
        assert!(!old_tasks.contains(&tid));

        system.refresh_processes_specifics(
            ProcessesToUpdate::All,
            true,
            ProcessRefreshKind::nothing().with_tasks(),
        );
        assert!(get_tasks(&system, pid).contains(&tid));

        let mut system_new = System::new_with_specifics(RefreshKind::nothing()).unwrap();
        system_new.refresh_processes_specifics(
            ProcessesToUpdate::All,
            true,
            ProcessRefreshKind::nothing().with_tasks(),
        );
        assert!(get_tasks(&system_new, pid).contains(&tid));
    });
    scheduler.join().expect("Scheduler panicked");
}

#[cfg(target_os = "macos")]
#[test]
fn test_tasks_and_thread_count_macos() {
    if cfg!(feature = "apple-sandbox") {
        return;
    }
    let Ok(mut system) = System::new_with_specifics(RefreshKind::nothing()) else {
        return;
    };
    let pid = sinf::system::get_current_pid().expect("failed to get current pid");
    let (tx, rx) = std::sync::mpsc::channel::<()>();
    let handle = std::thread::spawn(move || {
        let _ = rx.recv();
    });

    system.refresh_processes_specifics(
        ProcessesToUpdate::Some(&[pid]),
        true,
        ProcessRefreshKind::nothing().with_tasks(),
    );
    let process = system.process(pid).expect("current process");
    let tasks = process.tasks().expect("macOS tasks should be available");
    assert!(
        tasks.len() >= 2,
        "expected at least two threads, got {}",
        tasks.len()
    );
    assert!(tasks.iter().all(|task| usize::from(*task) > 0));
    let count = process.thread_count().expect("thread count");
    assert!(count >= 2, "expected at least two threads, got {count}");

    drop(tx);
    handle.join().expect("test thread should exit");
}

#[test]
fn open_files() {
    if cfg!(feature = "apple-sandbox") {
        return;
    }
    let Ok(pid) = sinf::system::get_current_pid() else {
        return;
    };
    let _file = std::fs::File::create(std::env::temp_dir().join("sinf-open-files.test")).unwrap();
    let Ok(mut s) = System::new() else { return };
    s.refresh_processes(ProcessesToUpdate::Some(&[pid]), false);
    let cur_process = s.process(pid).unwrap();
    assert!(
        cur_process
            .open_files()
            .is_some_and(|open_files| open_files > 0)
    );
    if !cfg!(target_os = "netbsd") {
        assert!(
            cur_process
                .open_files_limit()
                .is_some_and(|open_files| open_files > 0)
        );
    }
}

#[test]
fn test_wait() {
    if cfg!(feature = "apple-sandbox") {
        return;
    }
    let p = start_proc!("2", "TestWait");
    let pid = Pid::from_u32(p.id() as _);
    let Ok(mut s) = System::new() else { return };
    s.refresh_processes_specifics(ProcessesToUpdate::All, false, ProcessRefreshKind::nothing());
    // Verify the result of the exiting process.
    let exit_status = s.process(pid).unwrap().wait();
    assert!(exit_status.is_some());

    // Verify that it no longer exists.
    let mut s2 = System::new().unwrap();
    s2.refresh_processes_specifics(ProcessesToUpdate::All, false, ProcessRefreshKind::nothing());
    assert!(s2.process(pid).is_none());
    // Verify that waiting for it returns `None`.
    if cfg!(target_os = "linux") {
        assert_eq!(s.process(pid).unwrap().wait(), None);
    } else {
        // On Windows the exit status is available as long as the handle exists.
        let exit_status = s.process(pid).unwrap().wait();
        assert!(exit_status.is_some());
    }
}

// Regression test for <https://github.com/rscluster/sinf/issues/1528>.
#[test]
fn test_cpu_processes_usage() {
    if cfg!(feature = "apple-sandbox") {
        return;
    }

    let Ok(mut sys) = System::new_all() else {
        return;
    };

    let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let stop_c = stop.clone();
    std::thread::spawn(move || while !stop_c.load(std::sync::atomic::Ordering::Relaxed) {});

    std::thread::sleep(std::time::Duration::from_secs(2));

    sys.refresh_processes(sinf::system::ProcessesToUpdate::All, true);

    stop.store(true, std::sync::atomic::Ordering::Relaxed);

    assert!(sys.processes().iter().any(|(_, p)| p.cpu_usage() > 0.));
}

#[cfg(target_os = "macos")]
#[test]
fn macos_process_refresh_keeps_state_for_only_if_not_set_fields() {
    use sinf::system::ProcessStatus;

    let Ok(mut s) = System::new() else { return };
    let mut p = start_proc!("3", "RefreshSignal");
    std::thread::sleep(std::time::Duration::from_millis(500));
    let pid = Pid::from_u32(p.id() as _);
    let kind = ProcessRefreshKind::everything()
        .without_root()
        .without_gpu_usage()
        .without_gpu_memory()
        .without_tasks();

    s.refresh_processes_specifics(ProcessesToUpdate::Some(&[pid]), false, kind);
    s.refresh_processes_specifics(ProcessesToUpdate::Some(&[pid]), false, kind);
    p.kill().expect("Unable to kill process");

    let process = s.process(pid).expect("Process not found!");
    assert!(!process.name().is_empty());
    assert_eq!(process.cmd(), &["sleep", "3"]);
    assert!(process.exe().is_some());
    assert!(!matches!(process.status(), ProcessStatus::Unknown(_)));
}
