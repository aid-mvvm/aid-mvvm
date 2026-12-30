use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use aid_mvvm_core::{ApiResponse, CancelEffect, EffectId, Observer, ObserverId, Store};
use aid_mvvm_router::NavigationState;

use crate::config::SampleConfig;
use crate::navigation::project_navigation;
use crate::reducer::SampleReducer;
use crate::types::{
    AppDispatchOutcome, AppNavigationState, AppSnapshot, SampleEffect, SampleError, SampleEvent,
    SampleState,
};

struct DispatchDepthGuard<'a> {
    depth: &'a AtomicUsize,
}

impl Drop for DispatchDepthGuard<'_> {
    fn drop(&mut self) {
        self.depth.fetch_sub(1, Ordering::Relaxed);
    }
}

pub struct SampleClientCore {
    store: Store<SampleReducer>,
    parser: SampleReducer,
    config: SampleConfig,
    dispatch_depth: AtomicUsize,
}

impl SampleClientCore {
    pub fn new(config: SampleConfig) -> Result<Self, SampleError> {
        config.validate()?;
        let reducer = SampleReducer::new(config.clone());
        let initial = reducer.initial_state();
        let store = Store::new(reducer.clone(), initial);
        Ok(Self {
            store,
            parser: reducer,
            config,
            dispatch_depth: AtomicUsize::new(0),
        })
    }

    pub fn config(&self) -> SampleConfig {
        self.config.clone()
    }

    pub fn snapshot(&self) -> AppSnapshot {
        let snapshot = self.store.snapshot();
        AppSnapshot {
            revision: snapshot.revision,
            state: snapshot.state,
            closed: snapshot.closed,
        }
    }

    pub fn navigation_state(&self) -> AppNavigationState {
        self.snapshot().state.navigation
    }

    pub fn active_effect_ids(&self) -> Vec<EffectId> {
        self.store.active_effect_ids()
    }

    fn enter_dispatch(&self) -> (DispatchDepthGuard<'_>, usize) {
        let previous = self.dispatch_depth.fetch_add(1, Ordering::Relaxed);
        (
            DispatchDepthGuard {
                depth: &self.dispatch_depth,
            },
            previous,
        )
    }

    fn convert(
        outcome: aid_mvvm_core::DispatchOutcome<SampleState, SampleEffect, SampleError>,
        previous_depth: usize,
    ) -> AppDispatchOutcome {
        AppDispatchOutcome {
            snapshot: AppSnapshot {
                revision: outcome.snapshot.revision,
                state: outcome.snapshot.state,
                closed: outcome.snapshot.closed,
            },
            effects: outcome.effects,
            cancelled_effects: outcome.cancelled_effects,
            ignored: outcome.ignored,
            queued: previous_depth > 0 && !outcome.ignored,
            later_errors: outcome
                .later_errors
                .into_iter()
                .map(SampleError::from)
                .collect(),
        }
    }

    pub fn dispatch(&self, event: SampleEvent) -> Result<AppDispatchOutcome, SampleError> {
        let (_guard, previous) = self.enter_dispatch();
        let outcome = self.store.dispatch(event)?;
        Ok(Self::convert(outcome, previous))
    }

    pub fn submit_effect_result(
        &self,
        effect_id: &EffectId,
        event: SampleEvent,
    ) -> Result<AppDispatchOutcome, SampleError> {
        let (_guard, previous) = self.enter_dispatch();
        let outcome = self.store.dispatch_effect_result(effect_id, event)?;
        Ok(Self::convert(outcome, previous))
    }

    pub fn submit_api_response(
        &self,
        _effect_id: &EffectId,
        response: ApiResponse,
    ) -> Result<AppDispatchOutcome, SampleError> {
        let (_guard, previous) = self.enter_dispatch();
        let outcome = self.store.dispatch_api_response(&response, &self.parser)?;
        Ok(Self::convert(outcome, previous))
    }

    pub fn add_observer(&self, observer: impl Observer<SampleState> + 'static) -> ObserverId {
        self.store.add_observer(observer)
    }

    pub fn remove_observer(&self, observer_id: ObserverId) -> bool {
        self.store.remove_observer(observer_id)
    }

    pub fn close(&self) -> Vec<CancelEffect> {
        self.store.close_screen().cancelled_effects
    }
}

impl SampleClientCore {
    pub fn navigation_state_from(
        &self,
        state: &NavigationState<crate::types::SampleRoute>,
    ) -> AppNavigationState {
        project_navigation(state)
    }
}

pub type SharedSampleClientCore = Arc<SampleClientCore>;
