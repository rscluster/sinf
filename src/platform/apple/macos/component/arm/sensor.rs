use crate::sys::macos::ffi::hid::HidServiceClient;

pub(crate) struct ComponentInner {
    id: Option<String>,
    service: HidServiceClient,
    temperature: Option<f32>,
    label: String,
    max: f32,
    critical: Option<f32>,
    pub(crate) updated: bool,
}

impl ComponentInner {
    pub(crate) fn new(
        id: Option<String>,
        label: String,
        max: Option<f32>,
        critical: Option<f32>,
        service: HidServiceClient,
    ) -> Self {
        Self {
            id,
            service,
            label,
            max: max.unwrap_or(0.),
            critical,
            temperature: None,
            updated: true,
        }
    }

    pub(crate) fn temperature(&self) -> Option<f32> {
        self.temperature
    }

    pub(crate) fn max(&self) -> Option<f32> {
        Some(self.max)
    }

    pub(crate) fn critical(&self) -> Option<f32> {
        self.critical
    }

    pub(crate) fn label(&self) -> &str {
        &self.label
    }

    pub(crate) fn id(&self) -> Option<&str> {
        self.id.as_deref()
    }

    pub(crate) fn refresh(&mut self) {
        let Some(temperature) = self.service.temperature() else {
            self.temperature = None;
            return;
        };
        self.temperature = Some(temperature);
        if temperature > self.max {
            self.max = temperature;
        }
    }
}
