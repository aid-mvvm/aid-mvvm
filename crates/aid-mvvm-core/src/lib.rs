//! Core library crate for the aid-mvvm workspace.

pub mod api;
pub mod effect;
pub mod error;
pub mod reducer;
pub mod store;
pub mod testing;

pub use api::{ApiMethod, ApiRequest, ApiResponse, Header, ResponseParser};
pub use effect::{CancelEffect, EffectId, EffectTracker, HasEffectId};
pub use error::{CoreError, StoreError};
pub use reducer::{Reducer, Transition};
pub use store::{DispatchOutcome, DispatchResult, Observer, ObserverId, Snapshot, Store};
