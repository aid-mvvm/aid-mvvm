use std::sync::Arc;

use aid_mvvm_core::{ApiResponse, CancelEffect, EffectId, Observer, ObserverId, Snapshot};
use aid_mvvm_router::TabId;

use crate::config::SampleConfig;
use crate::engine::SampleClientCore;
use crate::types::{
    AppDispatchOutcome, AppNavigationState, AppSnapshot, SampleError, SampleEvent, SampleState,
};

#[uniffi::export(callback_interface)]
pub trait AppStateObserver: Send + Sync {
    fn on_snapshot(&self, snapshot: AppSnapshot);
}

struct ObserverAdapter {
    inner: Box<dyn AppStateObserver>,
}

impl Observer<SampleState> for ObserverAdapter {
    fn on_snapshot(&self, snapshot: &Snapshot<SampleState>) {
        self.inner.on_snapshot(AppSnapshot {
            revision: snapshot.revision,
            state: snapshot.state.clone(),
            closed: snapshot.closed,
        });
    }
}

#[derive(uniffi::Object)]
pub struct SampleApp {
    core: SampleClientCore,
}

#[uniffi::export]
impl SampleApp {
    #[uniffi::constructor]
    pub fn new(config: SampleConfig) -> Result<Arc<Self>, SampleError> {
        Ok(Arc::new(Self {
            core: SampleClientCore::new(config)?,
        }))
    }

    pub fn config(&self) -> SampleConfig {
        self.core.config()
    }

    pub fn snapshot(&self) -> AppSnapshot {
        self.core.snapshot()
    }

    pub fn navigation_state(&self) -> AppNavigationState {
        self.core.navigation_state()
    }

    pub fn active_effect_ids(&self) -> Vec<EffectId> {
        self.core.active_effect_ids()
    }

    pub fn dispatch(&self, event: SampleEvent) -> Result<AppDispatchOutcome, SampleError> {
        self.core.dispatch(event)
    }

    pub fn submit_effect_result(
        &self,
        effect_id: EffectId,
        event: SampleEvent,
    ) -> Result<AppDispatchOutcome, SampleError> {
        self.core.submit_effect_result(&effect_id, event)
    }

    pub fn submit_api_response(
        &self,
        effect_id: EffectId,
        response: ApiResponse,
    ) -> Result<AppDispatchOutcome, SampleError> {
        self.core.submit_api_response(&effect_id, response)
    }

    pub fn add_observer(&self, observer: Box<dyn AppStateObserver>) -> ObserverId {
        self.core.add_observer(ObserverAdapter { inner: observer })
    }

    pub fn remove_observer(&self, observer_id: ObserverId) -> bool {
        self.core.remove_observer(observer_id)
    }

    pub fn close(&self) -> Vec<CancelEffect> {
        self.core.close()
    }
}

pub fn _unused_tab_id(_: Option<TabId>) {}
