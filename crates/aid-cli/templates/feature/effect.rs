use aid_mvvm_core::{ApiRequest, EffectId, HasEffectId};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum __FEATURE_PASCAL__Effect {
    FetchItems { effect_id: EffectId, request: ApiRequest },
}

impl HasEffectId for __FEATURE_PASCAL__Effect {
    fn effect_id(&self) -> &EffectId {
        match self {
            __FEATURE_PASCAL__Effect::FetchItems { effect_id, .. } => effect_id,
        }
    }
}
