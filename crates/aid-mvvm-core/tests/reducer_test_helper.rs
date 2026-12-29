mod support;

use aid_mvvm_core::testing::{verify_reducer_error, verify_reducer_transition};
use support::{
    LoadStatus, SampleEffect, SampleError, SampleEvent, SampleReducer, SampleState, effect_id,
};

fn loaded_state() -> SampleState {
    SampleState {
        status: LoadStatus::Loaded,
        items: vec!["item-1".to_string()],
        selected_item: None,
        last_error: None,
    }
}

#[test]
fn verify_reducer_transition_returns_transition_when_state_and_effects_match() {
    let reducer = SampleReducer;
    let initial = SampleState::initial();
    let result = verify_reducer_transition(
        &reducer,
        &initial,
        SampleEvent::RequestLoad {
            effect_id: "eff-1".to_string(),
            query: "alpha".to_string(),
        },
        &SampleState {
            status: LoadStatus::Loading,
            items: Vec::new(),
            selected_item: None,
            last_error: None,
        },
        &[SampleEffect::FetchItems {
            effect_id: effect_id("eff-1"),
            query: "alpha".to_string(),
        }],
    );
    assert!(result.is_ok());
}

#[test]
fn verify_reducer_transition_reports_state_mismatch_when_state_differs() {
    let reducer = SampleReducer;
    let result = verify_reducer_transition(
        &reducer,
        &SampleState::initial(),
        SampleEvent::LoadSucceeded {
            items: vec!["item-1".to_string()],
        },
        &SampleState::initial(),
        &[],
    );
    assert!(matches!(
        result,
        Err(aid_mvvm_core::testing::ReducerMismatch::StateMismatch { .. })
    ));
}

#[test]
fn verify_reducer_transition_reports_effects_mismatch_when_effects_differ() {
    let reducer = SampleReducer;
    let result = verify_reducer_transition(
        &reducer,
        &SampleState::initial(),
        SampleEvent::RequestLoad {
            effect_id: "eff-1".to_string(),
            query: "alpha".to_string(),
        },
        &SampleState {
            status: LoadStatus::Loading,
            items: Vec::new(),
            selected_item: None,
            last_error: None,
        },
        &[],
    );
    assert!(matches!(
        result,
        Err(aid_mvvm_core::testing::ReducerMismatch::EffectsMismatch { .. })
    ));
}

#[test]
fn verify_reducer_transition_reports_both_mismatches_when_state_and_effects_differ() {
    let reducer = SampleReducer;
    let result = verify_reducer_transition(
        &reducer,
        &SampleState::initial(),
        SampleEvent::RequestLoad {
            effect_id: "eff-1".to_string(),
            query: "alpha".to_string(),
        },
        &SampleState::initial(),
        &[],
    );
    assert!(matches!(
        result,
        Err(aid_mvvm_core::testing::ReducerMismatch::StateAndEffectsMismatch { .. })
    ));
}

#[test]
fn verify_reducer_transition_reports_unexpected_error_when_reducer_returns_error() {
    let reducer = SampleReducer;
    let result = verify_reducer_transition(
        &reducer,
        &SampleState::initial(),
        SampleEvent::RequestLoad {
            effect_id: "eff-1".to_string(),
            query: String::new(),
        },
        &SampleState::initial(),
        &[],
    );
    assert!(matches!(
        result,
        Err(aid_mvvm_core::testing::ReducerMismatch::UnexpectedError { .. })
    ));
}

#[test]
fn verify_reducer_error_returns_error_when_reducer_returns_matching_error() {
    let reducer = SampleReducer;
    let result = verify_reducer_error(
        &reducer,
        &SampleState::initial(),
        SampleEvent::RequestLoad {
            effect_id: "eff-1".to_string(),
            query: String::new(),
        },
        &SampleError::EmptyQuery,
    );
    assert_eq!(result, Ok(SampleError::EmptyQuery));
}

#[test]
fn verify_reducer_error_reports_error_mismatch_when_reducer_returns_different_error() {
    let reducer = SampleReducer;
    let result = verify_reducer_error(
        &reducer,
        &loaded_state(),
        SampleEvent::SelectItem {
            item: "missing".to_string(),
        },
        &SampleError::EmptyQuery,
    );
    assert!(matches!(
        result,
        Err(aid_mvvm_core::testing::ReducerMismatch::ErrorMismatch { .. })
    ));
}

#[test]
fn verify_reducer_error_reports_unexpected_success_when_reducer_succeeds() {
    let reducer = SampleReducer;
    let result = verify_reducer_error(
        &reducer,
        &SampleState::initial(),
        SampleEvent::LoadSucceeded {
            items: vec!["item-1".to_string()],
        },
        &SampleError::EmptyQuery,
    );
    assert!(matches!(
        result,
        Err(aid_mvvm_core::testing::ReducerMismatch::UnexpectedSuccess { .. })
    ));
}
