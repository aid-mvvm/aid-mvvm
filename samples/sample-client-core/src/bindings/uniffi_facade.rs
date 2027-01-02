use std::sync::Arc;

use aid_mvvm_core::{
    ApiRequest, ApiResponse, CancelEffect, EffectId, Observer, ObserverId, Snapshot,
};
use aid_mvvm_router::ResolvedNavigationTransition;

use crate::config::SampleConfig;
use crate::engine::SampleClientCore;
use crate::features::gallery::{
    GalleryClientCore, GalleryDispatchOutcome, GalleryError, GalleryEvent, GalleryNavigationState,
    GallerySnapshot, GalleryState,
};
use crate::features::items::{
    ItemsClientCore, ItemsDispatchOutcome, ItemsError, ItemsEvent, ItemsNavigationState,
    ItemsSnapshot, ItemsState,
};
use crate::types::{
    AppDispatchOutcome, AppNavigationState, AppSnapshot, SampleError, SampleEvent, SampleState,
};

#[uniffi::export]
pub fn resolve_navigation_transition_reduced_motion(
    resolved: ResolvedNavigationTransition,
    reduced_motion: bool,
) -> Result<ResolvedNavigationTransition, SampleError> {
    aid_mvvm_router::resolve_transition_for_reduced_motion(resolved, reduced_motion)
        .map_err(SampleError::from)
}

#[uniffi::export]
pub fn reconstructed_stack_routes(
    stack: aid_mvvm_router::SerializedReconstructedStack,
) -> Vec<aid_mvvm_router::SerializedRoute> {
    stack
        .entries
        .iter()
        .map(|entry| entry.route.clone())
        .collect()
}

#[uniffi::export]
pub fn bundled_hierarchy_response(request: ApiRequest) -> ApiResponse {
    crate::bundled_hierarchy_response(&request)
}

#[uniffi::export]
pub fn replay_items_fixture_json(json: String) -> Result<String, ItemsError> {
    crate::items_conformance::replay(&json, "uniffi-fixture")
        .map_err(|message| ItemsError::InvalidConfig { message })?;
    Ok("ok".to_owned())
}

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

#[uniffi::export(callback_interface)]
pub trait GalleryStateObserver: Send + Sync {
    fn on_snapshot(&self, snapshot: GallerySnapshot);
}

struct GalleryObserverAdapter {
    inner: Box<dyn GalleryStateObserver>,
}

impl Observer<GalleryState> for GalleryObserverAdapter {
    fn on_snapshot(&self, snapshot: &Snapshot<GalleryState>) {
        self.inner.on_snapshot(GallerySnapshot {
            revision: snapshot.revision,
            state: snapshot.state.clone(),
            closed: snapshot.closed,
        });
    }
}

#[derive(uniffi::Object)]
pub struct GalleryApp {
    core: GalleryClientCore,
}

#[uniffi::export]
impl GalleryApp {
    #[uniffi::constructor]
    pub fn new(config: SampleConfig) -> Result<Arc<Self>, GalleryError> {
        Ok(Arc::new(Self {
            core: GalleryClientCore::new(config)?,
        }))
    }

    pub fn config(&self) -> SampleConfig {
        self.core.config()
    }

    pub fn snapshot(&self) -> GallerySnapshot {
        self.core.snapshot()
    }

    pub fn navigation_state(&self) -> GalleryNavigationState {
        self.core.navigation_state()
    }

    pub fn dispatch(&self, event: GalleryEvent) -> Result<GalleryDispatchOutcome, GalleryError> {
        self.core.dispatch(event)
    }

    pub fn add_observer(&self, observer: Box<dyn GalleryStateObserver>) -> ObserverId {
        self.core
            .add_observer(GalleryObserverAdapter { inner: observer })
    }

    pub fn remove_observer(&self, observer_id: ObserverId) -> bool {
        self.core.remove_observer(observer_id)
    }

    pub fn close(&self) -> Vec<CancelEffect> {
        self.core.close()
    }
}

#[uniffi::export(callback_interface)]
pub trait ItemsStateObserver: Send + Sync {
    fn on_snapshot(&self, snapshot: ItemsSnapshot);
}

struct ItemsObserverAdapter {
    inner: Box<dyn ItemsStateObserver>,
}

impl Observer<ItemsState> for ItemsObserverAdapter {
    fn on_snapshot(&self, snapshot: &Snapshot<ItemsState>) {
        self.inner.on_snapshot(ItemsSnapshot {
            revision: snapshot.revision,
            state: snapshot.state.clone(),
            closed: snapshot.closed,
        });
    }
}

#[derive(uniffi::Object)]
pub struct ItemsApp {
    core: ItemsClientCore,
}

#[uniffi::export]
impl ItemsApp {
    #[uniffi::constructor]
    pub fn new(config: SampleConfig) -> Result<Arc<Self>, ItemsError> {
        Ok(Arc::new(Self {
            core: ItemsClientCore::new(config)?,
        }))
    }

    pub fn config(&self) -> SampleConfig {
        self.core.config()
    }

    pub fn snapshot(&self) -> ItemsSnapshot {
        self.core.snapshot()
    }

    pub fn navigation_state(&self) -> ItemsNavigationState {
        self.core.navigation_state()
    }

    pub fn save_tabs(&self) -> Result<String, ItemsError> {
        self.core.save_tabs()
    }

    pub fn restore_tabs(&self, json: String) -> Result<ItemsDispatchOutcome, ItemsError> {
        self.core.dispatch(ItemsEvent::RestoreTabs { json })
    }

    pub fn active_effect_ids(&self) -> Vec<EffectId> {
        self.core.active_effect_ids()
    }

    pub fn dispatch(&self, event: ItemsEvent) -> Result<ItemsDispatchOutcome, ItemsError> {
        self.core.dispatch(event)
    }

    pub fn submit_effect_result(
        &self,
        effect_id: EffectId,
        event: ItemsEvent,
    ) -> Result<ItemsDispatchOutcome, ItemsError> {
        self.core.submit_effect_result(&effect_id, event)
    }

    pub fn submit_api_response(
        &self,
        effect_id: EffectId,
        response: ApiResponse,
    ) -> Result<ItemsDispatchOutcome, ItemsError> {
        self.core.submit_api_response(&effect_id, response)
    }

    pub fn add_observer(&self, observer: Box<dyn ItemsStateObserver>) -> ObserverId {
        self.core
            .add_observer(ItemsObserverAdapter { inner: observer })
    }

    pub fn remove_observer(&self, observer_id: ObserverId) -> bool {
        self.core.remove_observer(observer_id)
    }

    pub fn close(&self) -> Vec<CancelEffect> {
        self.core.close()
    }
}
