use super::*;

impl SystemInner {
    #[cfg(all(target_os = "macos", not(feature = "apple-sandbox")))]
    fn apply_cpu_min_interval(&mut self, refresh_kind: CpuRefreshKind) {
        if let Some(clock_info) = self.clock_info.as_mut() {
            clock_info.set_min_interval(refresh_kind.min_interval());
        }
    }

    pub(crate) fn refresh_cpu_specifics(&mut self, refresh_kind: CpuRefreshKind) {
        #[cfg(all(target_os = "macos", not(feature = "apple-sandbox")))]
        {
            self.apply_cpu_min_interval(refresh_kind);
        }
        self.cpus.refresh(refresh_kind, self.port);
    }

    pub(crate) fn refresh_cpu_list(&mut self, refresh_kind: CpuRefreshKind) {
        #[cfg(all(target_os = "macos", not(feature = "apple-sandbox")))]
        {
            self.apply_cpu_min_interval(refresh_kind);
        }
        self.cpus = CpusWrapper::new();
        self.cpus.refresh(refresh_kind, self.port);
    }

    pub(crate) fn global_cpu_usage(&self) -> f32 {
        self.cpus.global_cpu.percent()
    }

    pub(crate) fn cpus(&self) -> &[Cpu] {
        &self.cpus.cpus
    }
}
