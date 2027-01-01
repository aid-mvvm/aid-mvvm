use aid_mvvm_core::EffectId;
use serde::{Deserialize, Serialize};

use super::state::Item;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum __FEATURE_PASCAL__Event {
    Load,
    ItemsLoaded { effect_id: EffectId, items: Vec<Item> },
    Close,
}
