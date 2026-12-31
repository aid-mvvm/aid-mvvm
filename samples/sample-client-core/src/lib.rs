#[cfg(not(target_arch = "wasm32"))]
uniffi::setup_scaffolding!();

pub mod bindings;
pub mod config;
pub mod conformance;
pub mod engine;
pub mod navigation;
pub mod reducer;
pub mod types;

pub use config::SampleConfig;
pub use engine::SampleClientCore;
pub use reducer::SampleReducer;
pub use types::{
    AppDispatchOutcome, AppModalEntry, AppNavigationAction, AppNavigationState, AppSnapshot,
    CatalogItem, SampleEffect, SampleError, SampleEvent, SampleRoute, SampleState,
};

#[cfg(target_arch = "wasm32")]
pub use bindings::wasm_facade::SampleApp;
