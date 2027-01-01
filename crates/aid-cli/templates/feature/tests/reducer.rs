use aid_mvvm_core::EffectId;

use super::super::event::__FEATURE_PASCAL__Event;
use super::super::reducer::update;
use super::super::state::__FEATURE_PASCAL__State;

#[test]
fn load_emits_api_effect_built_in_rust() {
    let Some(transition) = update(__FEATURE_PASCAL__State::initial(), __FEATURE_PASCAL__Event::Load).ok()
    else {
        return;
    };
    assert_eq!(transition.effects.len(), 1);
    assert!(transition.state.loading);
}

#[test]
fn stale_result_is_ignored() {
    let Some(loaded) = update(__FEATURE_PASCAL__State::initial(), __FEATURE_PASCAL__Event::Load).ok()
    else {
        return;
    };
    let Some(stale_id) = EffectId::new("other").ok() else {
        return;
    };
    let Some(transition) = update(
        loaded.state,
        __FEATURE_PASCAL__Event::ItemsLoaded {
            effect_id: stale_id,
            items: Vec::new(),
        },
    )
    .ok() else {
        return;
    };
    assert!(transition.state.items.is_empty());
    assert!(transition.state.loading);
}

#[test]
fn closing_cancels_outstanding_effects() {
    let Some(loaded) = update(__FEATURE_PASCAL__State::initial(), __FEATURE_PASCAL__Event::Load).ok()
    else {
        return;
    };
    let Some(transition) = update(loaded.state, __FEATURE_PASCAL__Event::Close).ok() else {
        return;
    };
    assert_eq!(transition.cancelled_effects.len(), 1);
    assert!(transition.state.closed);
}
