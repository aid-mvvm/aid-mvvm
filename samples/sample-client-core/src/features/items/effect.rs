use aid_mvvm_core::{ApiRequest, EffectId, HasEffectId};
use serde::{Deserialize, Serialize};

#[cfg_attr(not(target_arch = "wasm32"), derive(uniffi::Enum))]
#[cfg_attr(target_arch = "wasm32", derive(tsify::Tsify))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ItemsEffect {
    FetchList {
        effect_id: EffectId,
        request: ApiRequest,
    },
    FetchDetail {
        effect_id: EffectId,
        item_id: String,
        request: ApiRequest,
    },
}

impl HasEffectId for ItemsEffect {
    fn effect_id(&self) -> &EffectId {
        match self {
            Self::FetchList { effect_id, .. } | Self::FetchDetail { effect_id, .. } => effect_id,
        }
    }
}
