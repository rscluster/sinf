use std::collections::HashSet;

use windows::Win32::Foundation::CloseHandle;
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, TH32CS_SNAPTHREAD, THREADENTRY32, Thread32First, Thread32Next,
};

use crate::Pid;

fn process_tasks(pid: Pid) -> Option<HashSet<Pid>> {
    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0).ok()?;
        let mut entry = THREADENTRY32 {
            dwSize: std::mem::size_of::<THREADENTRY32>() as u32,
            ..Default::default()
        };
        let mut tasks = HashSet::new();
        if Thread32First(snapshot, &mut entry).is_ok() {
            loop {
                if entry.th32OwnerProcessID == pid.as_u32() {
                    tasks.insert(Pid::from_u32(entry.th32ThreadID));
                }
                if Thread32Next(snapshot, &mut entry).is_err() {
                    break;
                }
            }
        }
        let _ = CloseHandle(snapshot);
        Some(tasks)
    }
}

impl super::ProcessInner {
    pub(crate) fn tasks(&self) -> Option<&HashSet<Pid>> {
        self.tasks_cache
            .get_or_init(|| process_tasks(self.pid))
            .as_ref()
    }
}
