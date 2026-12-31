#![cfg(all(
    feature = "system",
    any(target_os = "linux", target_os = "android", windows)
))]

use sinf::system::{Pid, ProcessesToUpdate, System, get_current_pid};

#[test]
fn open_files_lists_covers_only_requested_processes() {
    let Ok(pid) = get_current_pid() else {
        return;
    };
    let Ok(mut sys) = System::new() else {
        return;
    };
    sys.refresh_processes(ProcessesToUpdate::Some(&[pid]), false);
    let missing = Pid::from_u32(u32::MAX);
    let lists = sys.open_files_lists(&[pid, missing]);
    let files = lists.get(&pid).expect("current process present");
    assert!(!files.is_empty());
    assert!(files.iter().all(|path| !path.as_os_str().is_empty()));
    assert!(!lists.contains_key(&missing));
}
