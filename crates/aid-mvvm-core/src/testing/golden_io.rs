use crate::reducer::Reducer;
use crate::testing::golden::{
    GoldenReplayError, GoldenReplayResult, GoldenSequence, parse_golden_sequence,
    replay_golden_sequence, serialize_golden_sequence,
};
use std::path::Path;

pub fn verify_golden_file<R, NavState, F>(
    reducer: R,
    path: impl AsRef<Path>,
    next_navigation: F,
) -> GoldenReplayResult<R, NavState>
where
    R: Reducer,
    R::State: Clone + PartialEq + std::fmt::Debug + for<'de> serde::Deserialize<'de>,
    R::Event: Clone + for<'de> serde::Deserialize<'de>,
    R::Effect: Clone + PartialEq + std::fmt::Debug + for<'de> serde::Deserialize<'de>,
    NavState: Clone + PartialEq + std::fmt::Debug + for<'de> serde::Deserialize<'de>,
    R::Error: Clone + PartialEq + std::fmt::Debug + for<'de> serde::Deserialize<'de>,
    F: FnMut(&NavState, &R::State, &[R::Effect]) -> NavState,
{
    let path = path.as_ref();
    let contents = std::fs::read_to_string(path).map_err(|err| GoldenReplayError::Io {
        path: path.display().to_string(),
        message: err.to_string(),
    })?;
    let sequence = parse_golden_sequence(&contents)?;
    replay_golden_sequence(reducer, &sequence, next_navigation)
}

pub fn update_golden_file<State, Event, Effect, NavState, Error>(
    path: impl AsRef<Path>,
    sequence: &GoldenSequence<State, Event, Effect, NavState, Error>,
) -> Result<(), GoldenReplayError<State, Effect, NavState, Error>>
where
    State: serde::Serialize,
    Event: serde::Serialize,
    Effect: serde::Serialize,
    NavState: serde::Serialize,
    Error: serde::Serialize,
{
    let path = path.as_ref();
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent).map_err(|err| GoldenReplayError::Io {
            path: path.display().to_string(),
            message: err.to_string(),
        })?;
    }
    let json = serialize_golden_sequence(sequence)?;
    std::fs::write(path, json).map_err(|err| GoldenReplayError::Io {
        path: path.display().to_string(),
        message: err.to_string(),
    })
}
