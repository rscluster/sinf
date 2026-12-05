use crate::sys::ffi::process::VaClone;
use crate::{ProcessesToUpdate, System};
use std::time::Duration;

// A threadless process (such as a `PssCaptureSnapshot` clone) never exits: it is destroyed once every handle to it is closed.
#[test]
fn test_threadless_process_not_kept_alive() {
    let Ok(mut s) = System::new() else { return };
    let Some(clone) = VaClone::capture() else {
        return;
    };
    let clone_pid = clone.pid();

    s.refresh_processes(ProcessesToUpdate::All, true);
    assert!(s.process(clone_pid).is_some());

    // This closes the last handle to the clone, apart from any handle `System` may hold.
    clone.free();
    // Another test's `System` or an antivirus can briefly hold the clone as well.
    for _ in 0..5 {
        s.refresh_processes(ProcessesToUpdate::All, true);
        if s.process(clone_pid).is_none() {
            return;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    panic!("thread-less process {clone_pid} is still alive");
}
