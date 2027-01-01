use super::super::event::__FEATURE_PASCAL__Event;
use super::super::reducer::update;
use super::super::state::__FEATURE_PASCAL__State;

#[test]
fn load_then_close_sequence() {
    let Some(first) = update(__FEATURE_PASCAL__State::initial(), __FEATURE_PASCAL__Event::Load).ok()
    else {
        return;
    };
    let Some(second) = update(first.state, __FEATURE_PASCAL__Event::Close).ok() else {
        return;
    };
    assert!(second.state.closed);
    assert_eq!(second.cancelled_effects.len(), 1);
}
