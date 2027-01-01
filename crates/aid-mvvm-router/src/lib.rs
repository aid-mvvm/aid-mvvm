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
pub mod tab_transitions;
pub mod tabs;
pub mod transition;
pub mod transition_fixture;
pub mod transition_resolve;

pub use aid_mvvm_core::ScreenId;
pub use coordinator::{
    CoordinatorAction, CoordinatorError, CoordinatorFinishReason, CoordinatorHandler,
    CoordinatorId, CoordinatorInfo, CoordinatorOutcome, CoordinatorTree,
};
pub use deep_link::{
    DEFAULT_MAX_DEEP_LINK_STACK_DEPTH, DeepLinkError, ReconstructedStack, ScreenEntry,
    SerializedReconstructedStack, SerializedScreenEntry, assign_screen_ids, parse_deep_link,
    parse_deep_link_to_serialized, resolve_deep_link_stack, resolve_deep_link_stack_with_limit,
    resolve_route_stack, resolve_route_stack_with_limit,
};
pub use error::RouterError;
pub use event::{NavigationCommand, NavigationEvent};
pub use guard::{
    DEFAULT_MAX_GUARD_REDIRECTS, GuardDecision, GuardError, NavigationGuard,
    NavigationGuardDecision, evaluate_guards, evaluate_stack_guards,
};
pub use reducer::{RouterEffect, RouterReducer, reduce_navigation};
pub use route::{Route, RouteParam, SerializedRoute};
pub use state::{
    ModalEntry, ModalPresentation, NavigationRoot, NavigationStack, NavigationState,
    PopoverFallback, SheetDetent, TabId, TabStack,
};
pub use tab_transitions::{
    SerializedNavigationCommand, SerializedNavigationCommandOutcome, SerializedTabWorkspaceCommand,
    SerializedTabWorkspaceCommandOutcome, TabWorkspaceCommand, TabWorkspaceReduction,
    reduce_serialized_navigation_command, reduce_serialized_tab_workspace_command,
    reduce_tab_workspace_command,
};
pub use tabs::{
    DeepLinkTabPolicy, DocumentTab, SerializedDocumentTab, SerializedModalEntry,
    SerializedNavigationEvent, SerializedNavigationRoot, SerializedNavigationStack,
    SerializedNavigationState, SerializedTabStack, SerializedTabWorkspace,
    SerializedTabWorkspaceEvent, SerializedTabWorkspaceTransition, TabPlacement, TabWorkspace,
    TabWorkspaceEffect, TabWorkspaceEvent, TabWorkspaceReducer, reduce_serialized_tab_workspace,
    reduce_tab_workspace,
};
pub use transition::{
    BuiltInTransition, MAX_SHEET_DETENT_FRACTION_BPS, MAX_SPRING_DAMPING_RATIO_BPS,
    MAX_TRANSITION_DURATION_MS, NavigationTransition, NavigationTransitionDefaults,
    NavigationTransitionKind, REDUCED_MOTION_MAX_DURATION_MS, ResolvedNavigationTransition,
    SlideDirection, TransitionDirection, TransitionEasing, TransitionTiming,
    resolve_reduced_motion, resolve_transition_for_reduced_motion,
};
pub use transition_fixture::{
    replay_transition_conformance_json, transition_conformance_fixture_json,
};
pub use transition_resolve::{
    NavigationReduction, built_in_default_transition, reduce_navigation_command,
    reduce_navigation_deep_link, reduce_navigation_deep_link_stack,
    reduce_navigation_deep_link_stack_with_limits, resolve_navigation_transition,
};
