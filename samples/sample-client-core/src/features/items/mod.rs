//! Reference `items` feature for the sample client core.

pub mod effect;
pub mod event;
pub mod hierarchy_data;
pub mod reducer;
pub mod routes;
pub mod state;
pub mod tabs;

pub use effect::ItemsEffect;
pub use event::ItemsEvent;
pub use hierarchy_data::bundled_hierarchy_response;
pub use reducer::ItemsReducer;
pub use routes::{
    ItemsModalEntry, ItemsNavigationAction, ItemsNavigationState, ItemsRoute, action_to_event,
    initial_navigation, navigation_from_projection, parse_items_deep_link, project_navigation,
};
pub use state::{
    CollectionSummary, ItemDetail, ItemDetailStatus, ItemSummary, ItemsDispatchOutcome, ItemsError,
    ItemsListStatus, ItemsSnapshot, ItemsState, ScreenContent, ScreenEntryState, ScreenLoadStatus,
    SubDetail, SubDetailSummary,
};
pub use tabs::{
    HOME_TAB_ID, ItemsDocumentTab, ItemsTabWorkspace, detail_map, from_router_workspace,
    home_tab_id, initial_tab_workspace, item_tab_id, projection_from_workspace,
    sync_active_navigation, to_router_workspace, workspace_from_projection,
};

use std::sync::{Arc, Mutex};

#[cfg(target_arch = "wasm32")]
use std::rc::{Rc as SharedStore, Weak as WeakStore};
#[cfg(not(target_arch = "wasm32"))]
use std::sync::{Arc as SharedStore, Weak as WeakStore};

use aid_mvvm_core::{ApiResponse, CancelEffect, EffectId, Observer, ObserverId, Snapshot, Store};
use aid_mvvm_router::NavigationState;

use super::super::config::SampleConfig;

pub struct ItemsClientCore {
    store: SharedStore<Store<ItemsReducer>>,
    parser: ItemsReducer,
    config: SampleConfig,
}

struct DispatchObserverState {
    fired: bool,
    result: Option<Result<bool, ItemsError>>,
}

struct DispatchObserver {
    store: WeakStore<Store<ItemsReducer>>,
    queued_event: ItemsEvent,
    state: Arc<Mutex<DispatchObserverState>>,
}

impl Observer<ItemsState> for DispatchObserver {
    fn on_snapshot(&self, _snapshot: &Snapshot<ItemsState>) {
        let should_dispatch = match self.state.lock() {
            Ok(mut guard) => {
                if guard.fired {
                    false
                } else {
                    guard.fired = true;
                    true
                }
            }
            Err(poisoned) => {
                let mut guard = poisoned.into_inner();
                if guard.fired {
                    false
                } else {
                    guard.fired = true;
                    true
                }
            }
        };
        if !should_dispatch {
            return;
        }
        let Some(store) = self.store.upgrade() else {
            return;
        };
        let result = match store.dispatch(self.queued_event.clone()) {
            Ok(outcome) => Ok(outcome.queued),
            Err(error) => Err(ItemsError::from(error)),
        };
        match self.state.lock() {
            Ok(mut guard) => guard.result = Some(result),
            Err(poisoned) => {
                let mut guard = poisoned.into_inner();
                guard.result = Some(result);
            }
        }
    }
}

impl ItemsClientCore {
    pub fn new(config: SampleConfig) -> Result<Self, ItemsError> {
        config.validate()?;
        let reducer = ItemsReducer::new(config.clone());
        let initial = reducer.initial_state();
        let store = SharedStore::new(Store::new(reducer.clone(), initial));
        Ok(Self {
            store,
            parser: reducer,
            config,
        })
    }

    pub fn config(&self) -> SampleConfig {
        self.config.clone()
    }

    pub fn snapshot(&self) -> ItemsSnapshot {
        let snapshot = self.store.snapshot();
        ItemsSnapshot {
            revision: snapshot.revision,
            state: snapshot.state,
            closed: snapshot.closed,
        }
    }

    pub fn navigation_state(&self) -> ItemsNavigationState {
        self.snapshot().state.navigation
    }

    pub fn save_tabs(&self) -> Result<String, ItemsError> {
        let mut workspace = to_router_workspace(&self.snapshot().state.tabs)?;
        for tab in &mut workspace.tabs {
            tab.outstanding_effects.clear();
        }
        Ok(workspace.to_json()?)
    }

    pub fn active_effect_ids(&self) -> Vec<EffectId> {
        self.store.active_effect_ids()
    }

    fn convert(
        outcome: aid_mvvm_core::DispatchOutcome<ItemsState, ItemsEffect, ItemsError>,
    ) -> ItemsDispatchOutcome {
        ItemsDispatchOutcome {
            snapshot: ItemsSnapshot {
                revision: outcome.snapshot.revision,
                state: outcome.snapshot.state,
                closed: outcome.snapshot.closed,
            },
            effects: outcome.effects,
            cancelled_effects: outcome.cancelled_effects,
            ignored: outcome.ignored,
            queued: outcome.queued,
            later_errors: outcome
                .later_errors
                .into_iter()
                .map(ItemsError::from)
                .collect(),
            effect_schedules: outcome.effect_schedules,
            priority_changes: outcome.priority_changes,
        }
    }

    pub fn dispatch(&self, event: ItemsEvent) -> Result<ItemsDispatchOutcome, ItemsError> {
        let outcome = self.store.dispatch(event)?;
        Ok(Self::convert(outcome))
    }

    pub(crate) fn dispatch_with_observer(
        &self,
        event: ItemsEvent,
        queued_event: ItemsEvent,
    ) -> (
        Result<ItemsDispatchOutcome, ItemsError>,
        Option<Result<bool, ItemsError>>,
    ) {
        let state = Arc::new(Mutex::new(DispatchObserverState {
            fired: false,
            result: None,
        }));
        let observer = DispatchObserver {
            store: SharedStore::downgrade(&self.store),
            queued_event,
            state: Arc::clone(&state),
        };
        let observer_id = self.store.add_observer(observer);
        let outer = self.dispatch(event);
        self.store.remove_observer(observer_id);
        let inner = match state.lock() {
            Ok(guard) => guard.result.clone(),
            Err(poisoned) => poisoned.into_inner().result.clone(),
        };
        (outer, inner)
    }

    pub fn submit_effect_result(
        &self,
        effect_id: &EffectId,
        event: ItemsEvent,
    ) -> Result<ItemsDispatchOutcome, ItemsError> {
        let outcome = self.store.dispatch_effect_result(effect_id, event)?;
        Ok(Self::convert(outcome))
    }

    pub fn submit_api_response(
        &self,
        effect_id: &EffectId,
        response: ApiResponse,
    ) -> Result<ItemsDispatchOutcome, ItemsError> {
        if effect_id != &response.effect_id {
            return Ok(ItemsDispatchOutcome {
                snapshot: self.snapshot(),
                effects: Vec::new(),
                cancelled_effects: Vec::new(),
                ignored: true,
                queued: false,
                later_errors: Vec::new(),
                effect_schedules: Vec::new(),
                priority_changes: Vec::new(),
            });
        }
        let outcome = self.store.dispatch_api_response(&response, &self.parser)?;
        Ok(Self::convert(outcome))
    }

    pub fn add_observer(&self, observer: impl Observer<ItemsState> + 'static) -> ObserverId {
        self.store.add_observer(observer)
    }

    pub fn remove_observer(&self, observer_id: ObserverId) -> bool {
        self.store.remove_observer(observer_id)
    }

    pub fn close(&self) -> Vec<CancelEffect> {
        self.store.close_screen().cancelled_effects
    }

    pub fn navigation_from_projection(
        projection: &ItemsNavigationState,
    ) -> Result<NavigationState<ItemsRoute>, ItemsError> {
        navigation_from_projection(projection)
    }
}

#[cfg(test)]
mod tests;
