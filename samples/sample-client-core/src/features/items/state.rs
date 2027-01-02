use aid_mvvm_core::{CoreError, EffectId, StoreError};
use aid_mvvm_router::{DeepLinkError, RouterError};
use serde::{Deserialize, Serialize};

use super::routes::ItemsNavigationState;
use super::tabs::ItemsTabWorkspace;
use crate::types::SampleError;

#[cfg_attr(not(target_arch = "wasm32"), derive(uniffi::Record))]
#[cfg_attr(target_arch = "wasm32", derive(tsify::Tsify))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemSummary {
    pub id: String,
    pub title: String,
    pub subtitle: String,
}

#[cfg_attr(not(target_arch = "wasm32"), derive(uniffi::Record))]
#[cfg_attr(target_arch = "wasm32", derive(tsify::Tsify))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemDetail {
    pub id: String,
    pub title: String,
    pub subtitle: String,
    pub body: String,
}

#[cfg_attr(not(target_arch = "wasm32"), derive(uniffi::Enum))]
#[cfg_attr(target_arch = "wasm32", derive(tsify::Tsify))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ItemsListStatus {
    Idle,
    Loading,
    Empty,
    Loaded { items: Vec<ItemSummary> },
    Error { message: String },
}

#[cfg_attr(not(target_arch = "wasm32"), derive(uniffi::Enum))]
#[cfg_attr(target_arch = "wasm32", derive(tsify::Tsify))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ItemDetailStatus {
    Idle,
    Loading { item_id: String },
    Loaded { item: ItemDetail },
    Error { item_id: String, message: String },
}

#[cfg_attr(not(target_arch = "wasm32"), derive(uniffi::Record))]
#[cfg_attr(target_arch = "wasm32", derive(tsify::Tsify))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CollectionSummary {
    pub id: String,
    pub title: String,
    pub subtitle: String,
    pub item_count: u32,
}

#[cfg_attr(not(target_arch = "wasm32"), derive(uniffi::Record))]
#[cfg_attr(target_arch = "wasm32", derive(tsify::Tsify))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SubDetailSummary {
    pub id: String,
    pub title: String,
    pub summary: String,
}

#[cfg_attr(not(target_arch = "wasm32"), derive(uniffi::Record))]
#[cfg_attr(target_arch = "wasm32", derive(tsify::Tsify))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SubDetail {
    pub id: String,
    pub title: String,
    pub body: String,
}

#[cfg_attr(not(target_arch = "wasm32"), derive(uniffi::Enum))]
#[cfg_attr(target_arch = "wasm32", derive(tsify::Tsify))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ScreenContent {
    Collections {
        collections: Vec<CollectionSummary>,
    },
    CollectionItems {
        collection_id: String,
        title: String,
        items: Vec<ItemSummary>,
    },
    CollectionItemDetail {
        collection_id: String,
        item: ItemDetail,
        sub_details: Vec<SubDetailSummary>,
    },
    CollectionItemSubDetail {
        collection_id: String,
        item_id: String,
        detail: SubDetail,
    },
}

#[cfg_attr(not(target_arch = "wasm32"), derive(uniffi::Enum))]
#[cfg_attr(target_arch = "wasm32", derive(tsify::Tsify))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ScreenLoadStatus {
    Idle,
    Loading,
    Empty,
    Loaded { content: ScreenContent },
    Error { message: String },
}

#[cfg_attr(not(target_arch = "wasm32"), derive(uniffi::Record))]
#[cfg_attr(target_arch = "wasm32", derive(tsify::Tsify))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScreenEntryState {
    pub screen_id: aid_mvvm_core::ScreenId,
    pub route: super::routes::ItemsRoute,
    pub status: ScreenLoadStatus,
    pub active_effect_id: Option<EffectId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_schedule: Option<aid_mvvm_core::EffectSchedule>,
}

#[cfg_attr(not(target_arch = "wasm32"), derive(uniffi::Record))]
#[cfg_attr(target_arch = "wasm32", derive(tsify::Tsify))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemsState {
    pub list: ItemsListStatus,
    pub detail: ItemDetailStatus,
    pub active_list_effect_id: Option<EffectId>,
    pub active_detail_effect_id: Option<EffectId>,
    pub navigation: ItemsNavigationState,
    pub tabs: ItemsTabWorkspace,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub screen_entries: Vec<ScreenEntryState>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transition_gallery_requested: Option<bool>,
}

#[cfg_attr(not(target_arch = "wasm32"), derive(uniffi::Error))]
#[cfg_attr(target_arch = "wasm32", derive(tsify::Tsify))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ItemsError {
    #[error("item id must not be empty")]
    EmptyItemId,
    #[error("invalid config: {message}")]
    InvalidConfig { message: String },
    #[error("core error: {source}")]
    Core { source: CoreError },
    #[error("router error: {source}")]
    Router { source: RouterError },
    #[error("deep link error: {source}")]
    DeepLink { source: DeepLinkError },
}

impl From<CoreError> for ItemsError {
    fn from(source: CoreError) -> Self {
        Self::Core { source }
    }
}

impl From<RouterError> for ItemsError {
    fn from(source: RouterError) -> Self {
        Self::Router { source }
    }
}

impl From<DeepLinkError> for ItemsError {
    fn from(source: DeepLinkError) -> Self {
        Self::DeepLink { source }
    }
}

impl From<SampleError> for ItemsError {
    fn from(source: SampleError) -> Self {
        match source {
            SampleError::InvalidConfig { message } => Self::InvalidConfig { message },
            other => Self::InvalidConfig {
                message: format!("invalid sample config: {other}"),
            },
        }
    }
}

impl From<StoreError<ItemsError>> for ItemsError {
    fn from(source: StoreError<ItemsError>) -> Self {
        match source {
            StoreError::Core(source) => Self::Core { source },
            StoreError::Reducer(inner) => inner,
        }
    }
}

#[cfg_attr(not(target_arch = "wasm32"), derive(uniffi::Record))]
#[cfg_attr(target_arch = "wasm32", derive(tsify::Tsify))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemsSnapshot {
    pub revision: u32,
    pub state: ItemsState,
    pub closed: bool,
}

#[cfg_attr(not(target_arch = "wasm32"), derive(uniffi::Record))]
#[cfg_attr(target_arch = "wasm32", derive(tsify::Tsify))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemsDispatchOutcome {
    pub snapshot: ItemsSnapshot,
    pub effects: Vec<super::effect::ItemsEffect>,
    pub cancelled_effects: Vec<aid_mvvm_core::CancelEffect>,
    pub ignored: bool,
    pub queued: bool,
    pub later_errors: Vec<ItemsError>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub effect_schedules: Vec<aid_mvvm_core::EffectMetadata>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub priority_changes: Vec<aid_mvvm_core::EffectPriorityChange>,
}
