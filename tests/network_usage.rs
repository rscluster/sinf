#![cfg(all(
    feature = "system",
    any(target_os = "linux", target_os = "android", windows)
))]

use sinf::system::{Pid, ProcessesToUpdate, System, get_current_pid};

#[test]
fn batch_network_usages_match_single_process_query() {
    let Ok(pid) = get_current_pid() else {
        return;
    };
    let Ok(mut sys) = System::new() else {
        return;
    };
    sys.refresh_processes(ProcessesToUpdate::Some(&[pid]), false);
    let single = sys.process(pid).and_then(|process| process.network_usage());
    let missing = Pid::from_u32(u32::MAX);
    let batch = sys.process_network_usages(&[pid, missing]);
    assert!(!batch.contains_key(&missing));
    match single {
        Some(usage) => assert_eq!(batch.get(&pid), Some(&usage)),
        None => assert!(!batch.contains_key(&pid)),
    }
}
