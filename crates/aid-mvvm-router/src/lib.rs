//! Router library crate for the aid-mvvm workspace.

#[cfg(all(feature = "uniffi", not(target_arch = "wasm32")))]
uniffi::setup_scaffolding!();

pub mod coordinator;
pub mod deep_link;
pub mod error;
pub mod event;
pub mod guard;
pub mod reducer;
pub mod route;
pub mod state;
pub mod tabs;

pub use coordinator::{
    CoordinatorAction, CoordinatorError, CoordinatorFinishReason, CoordinatorHandler,
    CoordinatorId, CoordinatorInfo, CoordinatorOutcome, CoordinatorTree,
};
pub use deep_link::{DeepLinkError, parse_deep_link, parse_deep_link_to_serialized};
pub use error::RouterError;
pub use event::NavigationEvent;
pub use guard::{
    DEFAULT_MAX_GUARD_REDIRECTS, GuardDecision, GuardError, NavigationGuard,
    NavigationGuardDecision, evaluate_guards,
};
pub use reducer::{RouterEffect, RouterReducer, reduce_navigation};
pub use route::{Route, RouteParam, SerializedRoute};
pub use state::{
    ModalEntry, ModalPresentation, NavigationRoot, NavigationStack, NavigationState, TabId,
    TabStack,
};
pub use tabs::{
    DeepLinkTabPolicy, DocumentTab, SerializedDocumentTab, SerializedModalEntry,
    SerializedNavigationEvent, SerializedNavigationRoot, SerializedNavigationStack,
    SerializedNavigationState, SerializedTabStack, SerializedTabWorkspace,
    SerializedTabWorkspaceEvent, SerializedTabWorkspaceTransition, TabPlacement, TabWorkspace,
    TabWorkspaceEffect, TabWorkspaceEvent, TabWorkspaceReducer, reduce_serialized_tab_workspace,
    reduce_tab_workspace,
};
