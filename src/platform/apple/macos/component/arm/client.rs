use crate::sys::macos::ffi::hid::HidTemperatureClient;
use crate::{Component, Error};

use super::ComponentInner;

pub(crate) struct ComponentsInner {
    pub(crate) components: Vec<Component>,
    client: HidTemperatureClient,
}

impl ComponentsInner {
    pub(crate) fn new() -> Result<Self, Error> {
        Ok(Self {
            components: vec![],
            client: HidTemperatureClient::new(),
        })
    }

    pub(crate) fn list(&self) -> &[Component] {
        &self.components
    }

    pub(crate) fn list_mut(&mut self) -> &mut [Component] {
        &mut self.components
    }

    pub(crate) fn refresh(&mut self) {
        for service in self.client.services() {
            let Some(name) = service.name() else {
                continue;
            };
            let serial = service.serial();

            if let Some(component) = self
                .components
                .iter_mut()
                .find(|component| component.label() == name.as_str())
            {
                component.refresh();
                component.inner.updated = true;
                continue;
            }

            let mut component = ComponentInner::new(serial, name, None, None, service);
            component.refresh();

            self.components.push(Component { inner: component });
        }
    }
}
