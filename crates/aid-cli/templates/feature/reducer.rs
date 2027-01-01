use aid_mvvm_core::{ApiMethod, ApiRequest, EffectId};
use thiserror::Error;

use super::effect::__FEATURE_PASCAL__Effect;
use super::event::__FEATURE_PASCAL__Event;
use super::state::__FEATURE_PASCAL__State;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum __FEATURE_PASCAL__Error {
    #[error("invalid effect id: {message}")]
    InvalidEffectId { message: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Transition {
    pub state: __FEATURE_PASCAL__State,
    pub effects: Vec<__FEATURE_PASCAL__Effect>,
    pub cancelled_effects: Vec<EffectId>,
}

pub fn update(
    state: __FEATURE_PASCAL__State,
    event: __FEATURE_PASCAL__Event,
) -> Result<Transition, __FEATURE_PASCAL__Error> {
    let mut state = state;
    let mut effects = Vec::new();
    let mut cancelled_effects = Vec::new();
    match event {
        __FEATURE_PASCAL__Event::Load => {
            if state.loading || state.closed {
                return Ok(Transition {
                    state,
                    effects,
                    cancelled_effects,
                });
            }
            let effect_id = EffectId::new("load-items").map_err(|e| {
                __FEATURE_PASCAL__Error::InvalidEffectId {
                    message: e.to_string(),
                }
            })?;
            let request = ApiRequest {
                effect_id: effect_id.clone(),
                method: ApiMethod::Get,
                path: "/items".to_string(),
                headers: Vec::new(),
                body: None,
            };
            state.loading = true;
            state.active_effect_id = Some(effect_id.clone());
            effects.push(__FEATURE_PASCAL__Effect::FetchItems { effect_id, request });
        }
        __FEATURE_PASCAL__Event::ItemsLoaded { effect_id, items } => {
            if state.active_effect_id.as_ref() != Some(&effect_id) {
                return Ok(Transition {
                    state,
                    effects,
                    cancelled_effects,
                });
            }
            state.items = items;
            state.loading = false;
            state.active_effect_id = None;
        }
        __FEATURE_PASCAL__Event::Close => {
            if let Some(effect_id) = state.active_effect_id.take() {
                cancelled_effects.push(effect_id);
            }
            state.loading = false;
            state.closed = true;
        }
    }
    Ok(Transition {
        state,
        effects,
        cancelled_effects,
    })
}

pub fn parse_items_response(
    effect_id: &EffectId,
    body: &[u8],
) -> Result<__FEATURE_PASCAL__Event, __FEATURE_PASCAL__Error> {
    let items: Vec<super::state::Item> = serde_json::from_slice(body).map_err(|e| {
        __FEATURE_PASCAL__Error::InvalidEffectId {
            message: e.to_string(),
        }
    })?;
    Ok(__FEATURE_PASCAL__Event::ItemsLoaded {
        effect_id: effect_id.clone(),
        items,
    })
}
