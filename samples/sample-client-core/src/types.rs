use aid_mvvm_core::{ApiRequest, CancelEffect, CoreError, EffectId, StoreError};
use aid_mvvm_router::{DeepLinkError, ModalPresentation, RouterError, SerializedRoute, TabId};
use serde::{Deserialize, Serialize};

#[cfg_attr(not(target_arch = "wasm32"), derive(uniffi::Record))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CatalogItem {
    pub id: String,
    pub title: String,
    pub completed: bool,
}

#[cfg_attr(not(target_arch = "wasm32"), derive(uniffi::Enum))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SampleRoute {
    Home,
    ItemDetail { item_id: String },
    Settings,
    HelpModal,
}

#[cfg_attr(not(target_arch = "wasm32"), derive(uniffi::Record))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppModalEntry {
    pub stack: Vec<SampleRoute>,
    pub presentation: ModalPresentation,
}

#[cfg_attr(not(target_arch = "wasm32"), derive(uniffi::Record))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppNavigationState {
    pub active_tab: Option<TabId>,
    pub active_stack: Vec<SampleRoute>,
    pub modals: Vec<AppModalEntry>,
    pub current_route: SampleRoute,
    pub serialized_current: SerializedRoute,
}

#[cfg_attr(not(target_arch = "wasm32"), derive(uniffi::Enum))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum AppNavigationAction {
    Push {
        route: SampleRoute,
    },
    Pop,
    Back,
    PopToRoot,
    PresentModal {
        route: SampleRoute,
        presentation: ModalPresentation,
    },
    DismissModal,
    Reset {
        root: SampleRoute,
    },
}

#[cfg_attr(not(target_arch = "wasm32"), derive(uniffi::Record))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SampleState {
    pub environment: String,
    pub items: Vec<CatalogItem>,
    pub selected_item_id: Option<String>,
    pub loading: bool,
    pub last_error: Option<String>,
    pub navigation: AppNavigationState,
}

#[cfg_attr(not(target_arch = "wasm32"), derive(uniffi::Enum))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SampleEvent {
    LoadItems,
    ItemsLoaded { items: Vec<CatalogItem> },
    SelectItem { item_id: String },
    Navigate { action: AppNavigationAction },
    OpenDeepLink { url: String },
    FailWith { message: String },
}

#[cfg_attr(not(target_arch = "wasm32"), derive(uniffi::Enum))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SampleEffect {
    FetchItems {
        effect_id: EffectId,
        request: ApiRequest,
    },
    TrackSelection {
        effect_id: EffectId,
        item_id: String,
    },
}

impl aid_mvvm_core::HasEffectId for SampleEffect {
    fn effect_id(&self) -> &EffectId {
        match self {
            Self::FetchItems { effect_id, .. } | Self::TrackSelection { effect_id, .. } => {
                effect_id
            }
        }
    }
}

#[cfg_attr(not(target_arch = "wasm32"), derive(uniffi::Record))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppSnapshot {
    pub revision: u32,
    pub state: SampleState,
    pub closed: bool,
}

#[cfg_attr(not(target_arch = "wasm32"), derive(uniffi::Record))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppDispatchOutcome {
    pub snapshot: AppSnapshot,
    pub effects: Vec<SampleEffect>,
    pub cancelled_effects: Vec<CancelEffect>,
    pub ignored: bool,
    /// True only for a re-entrant call on the same thread while that thread
    /// is already dispatching, and only when the call was not ignored.
    /// A concurrent call from another thread that the store queues still
    /// returns empty effects and the snapshot from the moment it was queued,
    /// and the in-progress dispatch applies the event, but `queued` is
    /// false for that concurrent caller. The core outcome does not say
    /// whether a concurrent call was queued.
    pub queued: bool,
    pub later_errors: Vec<SampleError>,
}

#[cfg_attr(not(target_arch = "wasm32"), derive(uniffi::Error))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SampleError {
    #[error("invalid config: {message}")]
    InvalidConfig { message: String },
    #[error("item id must not be empty")]
    EmptyItemId,
    #[error("item not found: {item_id}")]
    ItemNotFound { item_id: String },
    #[error("domain error: {message}")]
    Domain { message: String },
    #[error("core error: {source}")]
    Core { source: CoreError },
    #[error("router error: {source}")]
    Router { source: RouterError },
    #[error("deep link error: {source}")]
    DeepLink { source: DeepLinkError },
}

impl From<CoreError> for SampleError {
    fn from(source: CoreError) -> Self {
        Self::Core { source }
    }
}

impl From<RouterError> for SampleError {
    fn from(source: RouterError) -> Self {
        Self::Router { source }
    }
}

impl From<DeepLinkError> for SampleError {
    fn from(source: DeepLinkError) -> Self {
        Self::DeepLink { source }
    }
}

impl From<StoreError<SampleError>> for SampleError {
    fn from(error: StoreError<SampleError>) -> Self {
        match error {
            StoreError::Core(source) => Self::Core { source },
            StoreError::Reducer(inner) => inner,
        }
    }
}
