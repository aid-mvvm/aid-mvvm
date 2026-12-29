use crate::reducer::{Reducer, Transition};

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ReducerMismatch<State, Effect, Error> {
    #[error(
        "expected success with state {expected_state:?} and effects {expected_effects:?}, but reducer returned error {actual_error:?}"
    )]
    UnexpectedError {
        expected_state: State,
        expected_effects: Vec<Effect>,
        actual_error: Error,
    },
    #[error(
        "expected error {expected_error:?}, but reducer succeeded with state {actual_state:?} and effects {actual_effects:?}"
    )]
    UnexpectedSuccess {
        expected_error: Error,
        actual_state: State,
        actual_effects: Vec<Effect>,
    },
    #[error("state mismatch: expected {expected:?}, actual {actual:?}")]
    StateMismatch { expected: State, actual: State },
    #[error("effects mismatch: expected {expected:?}, actual {actual:?}")]
    EffectsMismatch {
        expected: Vec<Effect>,
        actual: Vec<Effect>,
    },
    #[error(
        "state and effects mismatch: expected state {expected_state:?} with effects {expected_effects:?}, actual state {actual_state:?} with effects {actual_effects:?}"
    )]
    StateAndEffectsMismatch {
        expected_state: State,
        actual_state: State,
        expected_effects: Vec<Effect>,
        actual_effects: Vec<Effect>,
    },
    #[error("error mismatch: expected {expected:?}, actual {actual:?}")]
    ErrorMismatch { expected: Error, actual: Error },
}

pub type ReducerVerifyResult<R> = Result<
    Transition<<R as Reducer>::State, <R as Reducer>::Effect>,
    ReducerMismatch<<R as Reducer>::State, <R as Reducer>::Effect, <R as Reducer>::Error>,
>;
pub type ReducerErrorVerifyResult<R> = Result<
    <R as Reducer>::Error,
    ReducerMismatch<<R as Reducer>::State, <R as Reducer>::Effect, <R as Reducer>::Error>,
>;

pub fn verify_reducer_transition<R>(
    reducer: &R,
    initial_state: &R::State,
    event: R::Event,
    expected_state: &R::State,
    expected_effects: &[R::Effect],
) -> ReducerVerifyResult<R>
where
    R: Reducer,
    R::State: std::fmt::Debug,
    R::Effect: std::fmt::Debug + Clone + PartialEq,
    R::Error: std::fmt::Debug,
{
    let transition = match reducer.reduce(initial_state, event) {
        Ok(transition) => transition,
        Err(actual_error) => {
            return Err(ReducerMismatch::UnexpectedError {
                expected_state: expected_state.clone(),
                expected_effects: expected_effects.to_vec(),
                actual_error,
            });
        }
    };
    let state_matches = transition.state == *expected_state;
    let effects_matches = transition.effects.as_slice() == expected_effects;
    match (state_matches, effects_matches) {
        (true, true) => Ok(transition),
        (false, true) => Err(ReducerMismatch::StateMismatch {
            expected: expected_state.clone(),
            actual: transition.state,
        }),
        (true, false) => Err(ReducerMismatch::EffectsMismatch {
            expected: expected_effects.to_vec(),
            actual: transition.effects,
        }),
        (false, false) => Err(ReducerMismatch::StateAndEffectsMismatch {
            expected_state: expected_state.clone(),
            actual_state: transition.state,
            expected_effects: expected_effects.to_vec(),
            actual_effects: transition.effects,
        }),
    }
}

pub fn verify_reducer_error<R>(
    reducer: &R,
    initial_state: &R::State,
    event: R::Event,
    expected_error: &R::Error,
) -> ReducerErrorVerifyResult<R>
where
    R: Reducer,
    R::State: std::fmt::Debug,
    R::Effect: std::fmt::Debug + Clone + PartialEq,
    R::Error: std::fmt::Debug + Clone + PartialEq,
{
    match reducer.reduce(initial_state, event) {
        Ok(transition) => Err(ReducerMismatch::UnexpectedSuccess {
            expected_error: expected_error.clone(),
            actual_state: transition.state,
            actual_effects: transition.effects,
        }),
        Err(actual) if actual == *expected_error => Ok(actual),
        Err(actual) => Err(ReducerMismatch::ErrorMismatch {
            expected: expected_error.clone(),
            actual,
        }),
    }
}
