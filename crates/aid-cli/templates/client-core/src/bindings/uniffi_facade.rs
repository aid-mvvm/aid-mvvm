use std::sync::Arc;

use aid_mvvm_core::EffectId;

use crate::config::{AppConfig, AppError};
use crate::engine::{AppEvent, ClientCore};

#[derive(uniffi::Object)]
pub struct App {
    core: ClientCore,
}

#[uniffi::export]
impl App {
    #[uniffi::constructor]
    pub fn new(config: AppConfig) -> Result<Arc<Self>, AppError> {
        Ok(Arc::new(Self { core: ClientCore::new(config)? }))
    }
    pub fn config(&self) -> AppConfig { self.core.config() }
    pub fn active_effect_ids(&self) -> Vec<EffectId> { self.core.active_effect_ids() }
    pub fn dispatch(&self, event: AppEvent) -> Vec<EffectId> { self.core.dispatch(event) }
    pub fn close(&self) -> Vec<EffectId> { self.core.close() }
}
