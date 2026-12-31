use super::*;

pub(super) fn update_memory(entry: &mut ProcessInner, parts: &Parts, info: &SystemInfo) {
    // RSS and VSZ are already parsed from `/proc/<pid>/stat`; avoid a second
    // open/read of `/proc/<pid>/statm` for every process on every refresh.
    entry.memory = parts.resident_set_size.saturating_mul(info.page_size_b);
    entry.virtual_memory = parts.virtual_size;
}

pub(super) fn update_time_and_memory(
    entry: &mut ProcessInner,
    parts: &Parts,
    uptime: u64,
    info: &SystemInfo,
    refresh_kind: ProcessRefreshKind,
) {
    if refresh_kind.memory() {
        update_memory(entry, parts, info);
    }
    set_time(entry, parts.user_time, parts.system_time);
    entry.run_time = uptime.saturating_sub(entry.start_time_without_boot_time);
}
