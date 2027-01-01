use serde::{Deserialize, Serialize};

#[cfg_attr(
    all(feature = "uniffi", not(target_arch = "wasm32")),
    derive(uniffi::Error)
)]
#[cfg_attr(all(feature = "wasm", target_arch = "wasm32"), derive(tsify::Tsify))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum RouterError {
    #[error("navigation stack must contain at least a root route")]
    EmptyStack,
    #[error("tab id must not be empty")]
    EmptyTabId,
    #[error("duplicate tab id: {tab_id}")]
    DuplicateTabId { tab_id: String },
    #[error("tabbed navigation must contain at least one tab")]
    EmptyTabs,
    #[error("cannot switch tabs when navigation is not configured with tabs")]
    TabsNotConfigured,
    #[error("unknown tab id: {tab_id}")]
    UnknownTab { tab_id: String },
    #[error("cannot pop the root route")]
    CannotPopRoot,
    #[error("invalid navigation depth: {depth} (current depth: {current_depth})")]
    InvalidDepth { depth: u32, current_depth: u32 },
    #[error("no modal is currently presented")]
    NoModalToDismiss,
    #[error("invalid route path: {path}")]
    InvalidRoutePath { path: String },
    #[error("route parameter key must not be empty")]
    EmptyRouteParamKey,
    #[error("failed to deserialize route: {message}")]
    RouteDeserializationFailed { message: String },
    #[error("unknown route: {path}")]
    UnknownRoute { path: String },
    #[error("cannot close the pinned tab")]
    CannotClosePinnedTab,
    #[error("no active tab")]
    NoActiveTab,
    #[error("invalid tab index: {index} (tab count: {tab_count})")]
    InvalidTabIndex { index: u32, tab_count: u32 },
    #[error("duplicate effect id: {effect_id}")]
    DuplicateEffectId { effect_id: String },
    #[error("effect id must not be empty")]
    EmptyEffectId,
    #[error("cannot reorder the pinned tab")]
    CannotReorderPinnedTab,
    #[error("invalid tab workspace json: {message}")]
    TabWorkspaceJson { message: String },
    #[error("transition element key must not be empty")]
    EmptyTransitionElementKey,
    #[error("custom transition name must not be empty")]
    EmptyCustomTransitionName,
    #[error("invalid transition timing: {message}")]
    InvalidTransitionTiming { message: String },
    #[error("sheet modal must specify at least one detent")]
    EmptySheetDetents,
    #[error("invalid sheet detent: {message}")]
    InvalidSheetDetent { message: String },
    #[error("popover anchor key must not be empty")]
    EmptyPopoverAnchorKey,
    #[error("transition conformance failed: {message}")]
    TransitionConformanceFailed { message: String },
}
