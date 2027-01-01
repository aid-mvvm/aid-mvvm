pub mod effect;
pub mod event;
pub mod reducer;
pub mod routes;
pub mod state;

pub use effect::GalleryEffect;
pub use event::GalleryEvent;
pub use reducer::{
    GALLERY_HOME_TAB_ID, GalleryReducer, gallery_home_tab_id, initial_navigation,
    initial_tab_workspace, navigation_from_projection, project_navigation,
    project_navigation_with_transition,
};
pub use routes::GalleryRoute;
pub use state::{
    GalleryDispatchOutcome, GalleryDocumentTab, GalleryError, GalleryLastAction, GalleryModalEntry,
    GalleryNavigationState, GallerySnapshot, GalleryState, GalleryTabWorkspace,
};

#[cfg(target_arch = "wasm32")]
use std::rc::Rc as SharedStore;
#[cfg(not(target_arch = "wasm32"))]
use std::sync::Arc as SharedStore;

use aid_mvvm_core::{CancelEffect, Observer, ObserverId, Store};

use super::super::config::SampleConfig;

pub struct GalleryClientCore {
    store: SharedStore<Store<GalleryReducer>>,
    config: SampleConfig,
}

impl GalleryClientCore {
    pub fn new(config: SampleConfig) -> Result<Self, GalleryError> {
        config.validate()?;
        let reducer = GalleryReducer::new();
        let initial = reducer.initial_state();
        let store = SharedStore::new(Store::new(reducer, initial));
        Ok(Self { store, config })
    }

    pub fn config(&self) -> SampleConfig {
        self.config.clone()
    }

    pub fn snapshot(&self) -> GallerySnapshot {
        let snapshot = self.store.snapshot();
        GallerySnapshot {
            revision: snapshot.revision,
            state: snapshot.state,
            closed: snapshot.closed,
        }
    }

    pub fn navigation_state(&self) -> GalleryNavigationState {
        self.snapshot().state.navigation
    }

    fn convert(
        outcome: aid_mvvm_core::DispatchOutcome<GalleryState, GalleryEffect, GalleryError>,
    ) -> GalleryDispatchOutcome {
        GalleryDispatchOutcome {
            snapshot: GallerySnapshot {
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
                .map(GalleryError::from)
                .collect(),
            effect_schedules: outcome.effect_schedules,
            priority_changes: outcome.priority_changes,
        }
    }

    pub fn dispatch(&self, event: GalleryEvent) -> Result<GalleryDispatchOutcome, GalleryError> {
        let outcome = self.store.dispatch(event)?;
        Ok(Self::convert(outcome))
    }

    pub fn add_observer(&self, observer: impl Observer<GalleryState> + 'static) -> ObserverId {
        self.store.add_observer(observer)
    }

    pub fn remove_observer(&self, observer_id: ObserverId) -> bool {
        self.store.remove_observer(observer_id)
    }

    pub fn close(&self) -> Vec<CancelEffect> {
        self.store.close_screen().cancelled_effects
    }
}
