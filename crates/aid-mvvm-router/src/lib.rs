//! Router library crate for the aid-mvvm workspace.

#[cfg(all(feature = "uniffi", not(target_arch = "wasm32")))]
uniffi::setup_scaffolding!();

pub mod coordinator;
pub mod error;
pub mod event;
pub mod reducer;
pub mod route;
pub mod state;

pub use coordinator::{
    CoordinatorAction, CoordinatorError, CoordinatorFinishReason, CoordinatorHandler,
    CoordinatorId, CoordinatorInfo, CoordinatorOutcome, CoordinatorStatus, CoordinatorTree,
    PassThroughInterceptor, RouteDispatchDecision, RouteInterceptor,
};
pub use error::RouterError;
pub use event::NavigationEvent;
pub use reducer::{RouterEffect, RouterReducer, reduce_navigation};
pub use route::{Route, RouteParam, SerializedRoute};
pub use state::{
    ModalEntry, ModalPresentation, NavigationRoot, NavigationStack, NavigationState, TabId,
    TabStack,
};
