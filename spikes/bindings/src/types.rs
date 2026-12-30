use serde::{Deserialize, Serialize};
use thiserror::Error;

#[cfg_attr(not(target_arch = "wasm32"), derive(uniffi::Record))]
#[cfg_attr(target_arch = "wasm32", derive(tsify::Tsify))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CoreBoundaryBundle {
    pub effect_id: aid_mvvm_core::EffectId,
    pub cancel_effect: aid_mvvm_core::CancelEffect,
    pub header: aid_mvvm_core::Header,
    pub method: aid_mvvm_core::ApiMethod,
    pub request: aid_mvvm_core::ApiRequest,
    pub response: aid_mvvm_core::ApiResponse,
    pub observer_id: aid_mvvm_core::ObserverId,
}

#[cfg_attr(not(target_arch = "wasm32"), derive(uniffi::Record))]
#[cfg_attr(target_arch = "wasm32", derive(tsify::Tsify))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RouterBoundaryBundle {
    pub param: aid_mvvm_router::RouteParam,
    pub route: aid_mvvm_router::SerializedRoute,
    pub tab_id: aid_mvvm_router::TabId,
    pub presentation: aid_mvvm_router::ModalPresentation,
}

#[cfg_attr(not(target_arch = "wasm32"), derive(uniffi::Record))]
#[cfg_attr(target_arch = "wasm32", derive(tsify::Tsify))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GuardBoundaryBundle {
    pub decision: aid_mvvm_router::GuardDecision,
}

#[cfg_attr(not(target_arch = "wasm32"), derive(uniffi::Record))]
#[cfg_attr(target_arch = "wasm32", derive(tsify::Tsify))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CoordinatorBoundaryBundle {
    pub id: aid_mvvm_router::CoordinatorId,
    pub info: aid_mvvm_router::CoordinatorInfo,
    pub reason: aid_mvvm_router::CoordinatorFinishReason,
    pub outcome: aid_mvvm_router::CoordinatorOutcome,
}

#[cfg_attr(not(target_arch = "wasm32"), derive(uniffi::Record))]
#[cfg_attr(target_arch = "wasm32", derive(tsify::Tsify))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeyValue {
    pub key: String,
    pub value: String,
}

#[cfg_attr(not(target_arch = "wasm32"), derive(uniffi::Enum))]
#[cfg_attr(target_arch = "wasm32", derive(tsify::Tsify))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Route {
    Home,
    ItemDetail { id: String, tab: Option<String> },
    Settings,
}

#[cfg_attr(not(target_arch = "wasm32"), derive(uniffi::Record))]
#[cfg_attr(target_arch = "wasm32", derive(tsify::Tsify))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NavigationState {
    pub stack: Vec<Route>,
    pub modal: Option<Route>,
    pub active_tab: String,
}

#[cfg_attr(not(target_arch = "wasm32"), derive(uniffi::Enum))]
#[cfg_attr(target_arch = "wasm32", derive(tsify::Tsify))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Event {
    SelectItem { id: String },
    OpenSettings,
    GoBack,
    EffectCompleted { effect_id: String, payload: String },
}

#[cfg_attr(not(target_arch = "wasm32"), derive(uniffi::Enum))]
#[cfg_attr(target_arch = "wasm32", derive(tsify::Tsify))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Effect {
    FetchItem {
        effect_id: String,
        url: String,
        headers: Vec<KeyValue>,
    },
    CancelEffect {
        effect_id: String,
    },
}

#[cfg_attr(not(target_arch = "wasm32"), derive(uniffi::Record))]
#[cfg_attr(target_arch = "wasm32", derive(tsify::Tsify))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Snapshot {
    pub revision: u32,
    pub selected_item_id: Option<String>,
    pub items: Vec<String>,
    pub navigation: NavigationState,
}

#[cfg_attr(not(target_arch = "wasm32"), derive(uniffi::Record))]
#[cfg_attr(target_arch = "wasm32", derive(tsify::Tsify))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TransitionOutcome {
    pub snapshot: Snapshot,
    pub effects: Vec<Effect>,
}

#[cfg_attr(not(target_arch = "wasm32"), derive(uniffi::Error))]
#[cfg_attr(target_arch = "wasm32", derive(tsify::Tsify))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Error)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SpikeError {
    #[error("item id must not be empty")]
    EmptyItemId,
    #[error("cannot pop the root route")]
    CannotPopRoot,
    #[error("unknown route: {path}")]
    UnknownRoute { path: String },
    #[error("serialization failed: {message}")]
    SerializationFailed { message: String },
}

#[cfg(target_arch = "wasm32")]
impl From<SpikeError> for wasm_bindgen::JsValue {
    fn from(error: SpikeError) -> Self {
        serde_wasm_bindgen::to_value(&error)
            .unwrap_or_else(|_| wasm_bindgen::JsValue::from_str("SpikeError"))
    }
}
