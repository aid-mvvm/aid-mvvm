//! Core library crate for the aid-mvvm workspace.

#[cfg(all(feature = "uniffi", not(target_arch = "wasm32")))]
uniffi::setup_scaffolding!();

pub mod api;
pub mod effect;
pub mod error;
pub mod reducer;
pub mod store;
pub mod testing;

pub use api::{ApiMethod, ApiRequest, ApiResponse, Header, ResponseParser};
pub use effect::{
    CancelEffect, EffectId, EffectMetadata, EffectPriority, EffectPriorityChange, EffectSchedule,
    EffectTracker, HasEffectId, ScreenId, reconcile_screen_effects_on_back,
};
pub use error::{CoreError, StoreError};
pub use reducer::{Reducer, Transition};
pub use store::{DispatchOutcome, DispatchResult, Observer, ObserverId, Snapshot, Store};
