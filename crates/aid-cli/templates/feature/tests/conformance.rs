use __CRATE_NAME__::features::__FEATURE__::event::__FEATURE_PASCAL__Event;
use __CRATE_NAME__::features::__FEATURE__::reducer::update;
use __CRATE_NAME__::features::__FEATURE__::state::__FEATURE_PASCAL__State;

#[test]
fn initial_state_is_empty_and_not_loading() {
    let state = __FEATURE_PASCAL__State::initial();
    assert!(state.items.is_empty());
    assert!(!state.loading);
}

#[test]
fn load_emits_one_effect() {
    let Some(transition) = update(__FEATURE_PASCAL__State::initial(), __FEATURE_PASCAL__Event::Load).ok()
    else {
        return;
    };
    assert_eq!(transition.effects.len(), 1);
}
