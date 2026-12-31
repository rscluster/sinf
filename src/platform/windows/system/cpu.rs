use super::*;

impl SystemInner {
    pub(crate) fn refresh_cpu_specifics(&mut self, refresh_kind: CpuRefreshKind) {
        self.cpus.init_if_needed(refresh_kind);
        if refresh_kind.frequency() {
            self.cpus.get_frequencies();
        }
        if refresh_kind.usage() {
            self.cpus.refresh_usage(refresh_kind);
        }
    }

    pub(crate) fn refresh_cpu_list(&mut self, refresh_kind: CpuRefreshKind) {
        self.cpus = CpusWrapper::new();
        self.refresh_cpu_specifics(refresh_kind);
    }

    pub(crate) fn global_cpu_usage(&self) -> f32 {
        self.cpus.global_cpu_usage()
    }

    pub(crate) fn cpus(&self) -> &[Cpu] {
        self.cpus.cpus()
    }
}
