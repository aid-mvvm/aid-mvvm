use std::cell::Cell;

use aid_mvvm_core::{ApiResponse, CancelEffect, EffectId, Observer, ObserverId, Store};

use crate::config::SampleConfig;
use crate::reducer::SampleReducer;
use crate::types::{
    AppDispatchOutcome, AppNavigationState, AppSnapshot, SampleEffect, SampleError, SampleEvent,
    SampleState,
};

thread_local! {
    static DISPATCH_DEPTH: Cell<usize> = const { Cell::new(0) };
}

struct DispatchDepthGuard;

impl Drop for DispatchDepthGuard {
    fn drop(&mut self) {
        DISPATCH_DEPTH.with(|depth| depth.set(depth.get().saturating_sub(1)));
    }
}

pub struct SampleClientCore {
    store: Store<SampleReducer>,
    parser: SampleReducer,
    config: SampleConfig,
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

    fn enter_dispatch(&self) -> (DispatchDepthGuard, usize) {
        let previous = DISPATCH_DEPTH.with(|depth| {
            let previous = depth.get();
            depth.set(previous + 1);
            previous
        });
        (DispatchDepthGuard, previous)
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
        effect_id: &EffectId,
        response: ApiResponse,
    ) -> Result<AppDispatchOutcome, SampleError> {
        if effect_id != &response.effect_id {
            return Ok(AppDispatchOutcome {
                snapshot: self.snapshot(),
                effects: Vec::new(),
                cancelled_effects: Vec::new(),
                ignored: true,
                queued: false,
                later_errors: Vec::new(),
            });
        }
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
