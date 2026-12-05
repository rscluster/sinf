use super::*;

/// Disk I/O statistics read from `/proc/diskstats`.
#[derive(Debug, Default, PartialEq)]
pub(super) struct DiskStat {
    pub(super) reads_completed: u64,
    pub(super) sectors_read: u64,
    pub(super) ms_reading: u64,
    pub(super) writes_completed: u64,
    pub(super) sectors_written: u64,
    pub(super) ms_writing: u64,
    pub(super) ios_in_progress: u64,
    pub(super) ms_io: u64,
    pub(super) weighted_ms_io: u64,
}

impl DiskStat {
    /// Returns the name and the values of interest.
    fn new_from_line(line: &str) -> Option<(String, Self)> {
        let mut iter = line.split_whitespace();
        // 3rd field.
        let name = iter.nth(2).map(ToString::to_string)?;
        let mut next = || {
            iter.next()
                .and_then(|value| u64::from_str(value).ok())
                .unwrap_or(0)
        };
        let reads_completed = next();
        let _reads_merged = next();
        let sectors_read = next();
        let ms_reading = next();
        let writes_completed = next();
        let _writes_merged = next();
        let sectors_written = next();
        let ms_writing = next();
        let ios_in_progress = next();
        let ms_io = next();
        let weighted_ms_io = next();
        Some((
            name,
            Self {
                reads_completed,
                sectors_read,
                ms_reading,
                writes_completed,
                sectors_written,
                ms_writing,
                ios_in_progress,
                ms_io,
                weighted_ms_io,
            },
        ))
    }
}

pub(super) fn disk_stats(refresh_kind: &DiskRefreshKind) -> HashMap<String, DiskStat> {
    if refresh_kind.io_usage() {
        let path = "/proc/diskstats";
        match fs::read_to_string(path) {
            Ok(content) => disk_stats_inner(&content),
            Err(_error) => {
                sinf_debug!("failed to read {path:?}: {_error:?}");
                HashMap::new()
            }
        }
    } else {
        Default::default()
    }
}

// Split out so that it can be tested.
pub(super) fn disk_stats_inner(content: &str) -> HashMap<String, DiskStat> {
    let mut data = HashMap::new();

    for line in content.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        if let Some((name, stats)) = DiskStat::new_from_line(line) {
            data.insert(name, stats);
        }
    }
    data
}
