use aid_mvvm_core::{CoreError, EffectId, StoreError};
use aid_mvvm_router::{DeepLinkError, ResolvedNavigationTransition, RouterError};
use serde::{Deserialize, Serialize};

use super::routes::GalleryRoute;
use crate::types::SampleError;

#[cfg_attr(not(target_arch = "wasm32"), derive(uniffi::Record))]
#[cfg_attr(target_arch = "wasm32", derive(tsify::Tsify))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GalleryModalEntry {
    pub stack: Vec<GalleryRoute>,
    pub presentation: aid_mvvm_router::ModalPresentation,
}

#[cfg_attr(not(target_arch = "wasm32"), derive(uniffi::Record))]
#[cfg_attr(target_arch = "wasm32", derive(tsify::Tsify))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GalleryNavigationState {
    pub active_stack: Vec<GalleryRoute>,
    pub modals: Vec<GalleryModalEntry>,
    pub current_route: GalleryRoute,
    pub serialized_current: aid_mvvm_router::SerializedRoute,
    #[serde(default)]
    pub last_transition: Option<ResolvedNavigationTransition>,
}

#[cfg_attr(not(target_arch = "wasm32"), derive(uniffi::Record))]
#[cfg_attr(target_arch = "wasm32", derive(tsify::Tsify))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GalleryDocumentTab {
    pub id: aid_mvvm_router::TabId,
    pub title: String,
    pub pinned: bool,
    pub navigation: GalleryNavigationState,
    pub outstanding_effects: Vec<EffectId>,
}

#[cfg_attr(not(target_arch = "wasm32"), derive(uniffi::Record))]
#[cfg_attr(target_arch = "wasm32", derive(tsify::Tsify))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GalleryTabWorkspace {
    pub tabs: Vec<GalleryDocumentTab>,
    pub active_tab: Option<aid_mvvm_router::TabId>,
    #[serde(default)]
    pub last_transition: Option<ResolvedNavigationTransition>,
}

#[cfg_attr(not(target_arch = "wasm32"), derive(uniffi::Enum))]
#[cfg_attr(target_arch = "wasm32", derive(tsify::Tsify))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum GalleryLastAction {
    OpenGallery,
    CloseGallery,
    Push,
    Pop,
    Back,
    PopToRoot,
    SlideLeading,
    SlideTrailing,
    SlideUp,
    SlideDown,
    Fade,
    Scale,
    Sheet,
    FullScreen,
    Popover,
    Alert,
    DismissModal,
    DismissAllModals,
    SwitchTab,
    OpenDocumentTab,
    CloseDocumentTab,
    ReorderDocumentTab,
    SelectDocumentTab,
    Replace,
    Reset,
    ZoomWithSource,
    ZoomWithoutSource,
    DeepLink,
    Restore,
    CustomRegistered,
    CustomUnregistered,
    PerRouteOverride,
    PerCommandOverride,
    ReturnToMenu,
}

#[cfg_attr(not(target_arch = "wasm32"), derive(uniffi::Record))]
#[cfg_attr(target_arch = "wasm32", derive(tsify::Tsify))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GalleryState {
    pub navigation: GalleryNavigationState,
    pub tabs: GalleryTabWorkspace,
    pub last_action: Option<GalleryLastAction>,
    pub custom_registered: Option<bool>,
    #[serde(default)]
    pub open: bool,
}

#[cfg_attr(not(target_arch = "wasm32"), derive(uniffi::Record))]
#[cfg_attr(target_arch = "wasm32", derive(tsify::Tsify))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GallerySnapshot {
    pub revision: u32,
    pub state: GalleryState,
    pub closed: bool,
}

#[cfg_attr(not(target_arch = "wasm32"), derive(uniffi::Record))]
#[cfg_attr(target_arch = "wasm32", derive(tsify::Tsify))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GalleryDispatchOutcome {
    pub snapshot: GallerySnapshot,
    pub effects: Vec<super::effect::GalleryEffect>,
    pub cancelled_effects: Vec<aid_mvvm_core::CancelEffect>,
    pub ignored: bool,
    pub queued: bool,
    pub later_errors: Vec<GalleryError>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub effect_schedules: Vec<aid_mvvm_core::EffectMetadata>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub priority_changes: Vec<aid_mvvm_core::EffectPriorityChange>,
}

#[cfg_attr(not(target_arch = "wasm32"), derive(uniffi::Error))]
#[cfg_attr(target_arch = "wasm32", derive(tsify::Tsify))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum GalleryError {
    #[error("gallery id must not be empty")]
    EmptyId,
    #[error("invalid config: {message}")]
    InvalidConfig { message: String },
    #[error("core error: {source}")]
    Core { source: CoreError },
    #[error("router error: {source}")]
    Router { source: RouterError },
    #[error("deep link error: {source}")]
    DeepLink { source: DeepLinkError },
}

impl From<CoreError> for GalleryError {
    fn from(source: CoreError) -> Self {
        Self::Core { source }
    }
}

impl From<RouterError> for GalleryError {
    fn from(source: RouterError) -> Self {
        Self::Router { source }
    }
}

impl From<DeepLinkError> for GalleryError {
    fn from(source: DeepLinkError) -> Self {
        Self::DeepLink { source }
    }
}

impl From<SampleError> for GalleryError {
    fn from(source: SampleError) -> Self {
        match source {
            SampleError::InvalidConfig { message } => Self::InvalidConfig { message },
            other => Self::InvalidConfig {
                message: format!("invalid sample config: {other}"),
            },
        }
    }
}

impl From<StoreError<GalleryError>> for GalleryError {
    fn from(source: StoreError<GalleryError>) -> Self {
        match source {
            StoreError::Core(source) => Self::Core { source },
            StoreError::Reducer(inner) => inner,
        }
    }
}
