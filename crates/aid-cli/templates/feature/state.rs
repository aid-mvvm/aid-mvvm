use aid_mvvm_core::EffectId;
use aid_mvvm_router::NavigationState;
use serde::{Deserialize, Serialize};

use super::routes::__FEATURE_PASCAL__Route;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Item {
    pub id: String,
    pub title: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct __FEATURE_PASCAL__State {
    pub items: Vec<Item>,
    pub loading: bool,
    pub active_effect_id: Option<EffectId>,
    pub closed: bool,
    pub navigation: NavigationState<__FEATURE_PASCAL__Route>,
}

impl __FEATURE_PASCAL__State {
    pub fn initial() -> Self {
        Self {
            items: Vec::new(),
            loading: false,
            active_effect_id: None,
            closed: false,
            navigation: NavigationState::with_root(__FEATURE_PASCAL__Route::List),
        }
    }
}
