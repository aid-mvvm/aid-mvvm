use crate::effect::{CancelEffect, EffectId, EffectMetadata, EffectPriorityChange};
use crate::error::{CoreError, StoreError};
use crate::reducer::Reducer;
use crate::store::Store;
use serde::{Deserialize, Serialize};

pub const GOLDEN_SCHEMA_VERSION: u32 = 1;

fn default_none<T>() -> Option<T> {
    None
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GoldenSequence<State, Event, Effect, NavState, Error> {
    pub schema_version: u32,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    pub initial_state: State,
    pub initial_navigation: NavState,
    pub steps: Vec<GoldenStep<State, Event, Effect, NavState, Error>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum GoldenInput<Event> {
    Event { event: Event },
    EffectResult { effect_id: EffectId, event: Event },
    CloseScreen,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum GoldenErrorRecord<Error> {
    Core { error: CoreError },
    Reducer { error: Error },
}

impl<Error> From<StoreError<Error>> for GoldenErrorRecord<Error> {
    fn from(error: StoreError<Error>) -> Self {
        match error {
            StoreError::Core(error) => GoldenErrorRecord::Core { error },
            StoreError::Reducer(error) => GoldenErrorRecord::Reducer { error },
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GoldenStepOutcome<State, Effect, NavState, Error> {
    pub state: State,
    pub effects: Vec<Effect>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cancelled_effects: Vec<CancelEffect>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub effect_schedules: Vec<EffectMetadata>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub priority_changes: Vec<EffectPriorityChange>,
    pub navigation: NavState,
    #[serde(default)]
    pub ignored: bool,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub error: Option<GoldenErrorRecord<Error>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GoldenStep<State, Event, Effect, NavState, Error> {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    pub input: GoldenInput<Event>,
    pub expected: GoldenStepOutcome<State, Effect, NavState, Error>,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum GoldenReplayError<State, Effect, NavState, Error> {
    #[error("unsupported golden schema version: expected {expected}, found {found}")]
    UnsupportedSchemaVersion { expected: u32, found: u32 },
    #[error("failed to parse golden JSON: {message}")]
    JsonParse { message: String },
    #[error("failed to serialize golden JSON: {message}")]
    JsonSerialize { message: String },
    #[error("golden file I/O error at {path}: {message}")]
    Io { path: String, message: String },
    #[error(
        "golden step mismatch in sequence '{sequence_name}' at step {step_index} (label: {label:?}): differing fields {differing_fields:?}; expected {expected:?}, actual {actual:?}"
    )]
    StepMismatch {
        sequence_name: String,
        step_index: usize,
        label: Option<String>,
        differing_fields: Vec<String>,
        expected: Box<GoldenStepOutcome<State, Effect, NavState, Error>>,
        actual: Box<GoldenStepOutcome<State, Effect, NavState, Error>>,
    },
}

pub type GoldenParseResult<State, Event, Effect, NavState, Error> = Result<
    GoldenSequence<State, Event, Effect, NavState, Error>,
    GoldenReplayError<State, Effect, NavState, Error>,
>;
pub type GoldenReplayResult<R, NavState> = Result<
    (),
    GoldenReplayError<
        <R as Reducer>::State,
        <R as Reducer>::Effect,
        NavState,
        <R as Reducer>::Error,
    >,
>;

pub fn parse_golden_sequence<State, Event, Effect, NavState, Error>(
    json: &str,
) -> GoldenParseResult<State, Event, Effect, NavState, Error>
where
    State: for<'de> Deserialize<'de>,
    Event: for<'de> Deserialize<'de>,
    Effect: for<'de> Deserialize<'de>,
    NavState: for<'de> Deserialize<'de>,
    Error: for<'de> Deserialize<'de>,
{
    let sequence: GoldenSequence<State, Event, Effect, NavState, Error> =
        serde_json::from_str(json).map_err(|err| GoldenReplayError::JsonParse {
            message: err.to_string(),
        })?;
    if sequence.schema_version != GOLDEN_SCHEMA_VERSION {
        return Err(GoldenReplayError::UnsupportedSchemaVersion {
            expected: GOLDEN_SCHEMA_VERSION,
            found: sequence.schema_version,
        });
    }
    Ok(sequence)
}

pub fn serialize_golden_sequence<State, Event, Effect, NavState, Error>(
    sequence: &GoldenSequence<State, Event, Effect, NavState, Error>,
) -> Result<String, GoldenReplayError<State, Effect, NavState, Error>>
where
    State: Serialize,
    Event: Serialize,
    Effect: Serialize,
    NavState: Serialize,
    Error: Serialize,
{
    let mut json =
        serde_json::to_string_pretty(sequence).map_err(|err| GoldenReplayError::JsonSerialize {
            message: err.to_string(),
        })?;
    json.push('\n');
    Ok(json)
}

fn execute_step<R, NavState, F>(
    store: &Store<R>,
    input: &GoldenInput<R::Event>,
    navigation: &mut NavState,
    next_navigation: &mut F,
) -> GoldenStepOutcome<R::State, R::Effect, NavState, R::Error>
where
    R: Reducer,
    R::State: Clone,
    R::Event: Clone,
    R::Effect: Clone,
    NavState: Clone,
    F: FnMut(&NavState, &R::State, &[R::Effect]) -> NavState,
{
    let result = match input {
        GoldenInput::Event { event } => store.dispatch(event.clone()),
        GoldenInput::EffectResult { effect_id, event } => {
            store.dispatch_effect_result(effect_id, event.clone())
        }
        GoldenInput::CloseScreen => Ok(store.close_screen()),
    };
    match result {
        Ok(outcome) => {
            if !outcome.ignored {
                *navigation =
                    next_navigation(navigation, &outcome.snapshot.state, &outcome.effects);
            }
            let effect_schedules = if outcome
                .effect_schedules
                .iter()
                .any(|metadata| !metadata.is_default_schedule())
            {
                outcome.effect_schedules.clone()
            } else {
                Vec::new()
            };
            let priority_changes = outcome.priority_changes.clone();
            GoldenStepOutcome {
                state: outcome.snapshot.state,
                effects: outcome.effects,
                cancelled_effects: outcome.cancelled_effects,
                effect_schedules,
                priority_changes,
                navigation: navigation.clone(),
                ignored: outcome.ignored,
                error: None,
            }
        }
        Err(err) => GoldenStepOutcome {
            state: store.snapshot().state,
            effects: Vec::new(),
            cancelled_effects: Vec::new(),
            effect_schedules: Vec::new(),
            priority_changes: Vec::new(),
            navigation: navigation.clone(),
            ignored: false,
            error: Some(GoldenErrorRecord::from(err)),
        },
    }
}

pub fn replay_golden_sequence<R, NavState, F>(
    reducer: R,
    sequence: &GoldenSequence<R::State, R::Event, R::Effect, NavState, R::Error>,
    mut next_navigation: F,
) -> GoldenReplayResult<R, NavState>
where
    R: Reducer,
    R::State: Clone + PartialEq + std::fmt::Debug,
    R::Event: Clone,
    R::Effect: Clone + PartialEq + std::fmt::Debug,
    NavState: Clone + PartialEq + std::fmt::Debug,
    R::Error: Clone + PartialEq + std::fmt::Debug,
    F: FnMut(&NavState, &R::State, &[R::Effect]) -> NavState,
{
    if sequence.schema_version != GOLDEN_SCHEMA_VERSION {
        return Err(GoldenReplayError::UnsupportedSchemaVersion {
            expected: GOLDEN_SCHEMA_VERSION,
            found: sequence.schema_version,
        });
    }
    let store = Store::new(reducer, sequence.initial_state.clone());
    let mut navigation = sequence.initial_navigation.clone();
    for (step_index, step) in sequence.steps.iter().enumerate() {
        let actual = execute_step(&store, &step.input, &mut navigation, &mut next_navigation);
        let mut differing_fields = Vec::new();
        if actual.state != step.expected.state {
            differing_fields.push("state".to_string());
        }
        if actual.effects != step.expected.effects {
            differing_fields.push("effects".to_string());
        }
        if actual.cancelled_effects != step.expected.cancelled_effects {
            differing_fields.push("cancelled_effects".to_string());
        }
        if actual.effect_schedules != step.expected.effect_schedules {
            differing_fields.push("effect_schedules".to_string());
        }
        if actual.priority_changes != step.expected.priority_changes {
            differing_fields.push("priority_changes".to_string());
        }
        if actual.navigation != step.expected.navigation {
            differing_fields.push("navigation".to_string());
        }
        if actual.ignored != step.expected.ignored {
            differing_fields.push("ignored".to_string());
        }
        if actual.error != step.expected.error {
            differing_fields.push("error".to_string());
        }
        if !differing_fields.is_empty() {
            return Err(GoldenReplayError::StepMismatch {
                sequence_name: sequence.name.clone(),
                step_index,
                label: step.label.clone(),
                differing_fields,
                expected: Box::new(step.expected.clone()),
                actual: Box::new(actual),
            });
        }
    }
    Ok(())
}

pub fn record_golden_sequence<R, NavState, F>(
    reducer: R,
    name: impl Into<String>,
    description: Option<String>,
    initial_state: R::State,
    initial_navigation: NavState,
    inputs: Vec<(Option<String>, GoldenInput<R::Event>)>,
    mut next_navigation: F,
) -> GoldenSequence<R::State, R::Event, R::Effect, NavState, R::Error>
where
    R: Reducer,
    R::State: Clone,
    R::Event: Clone,
    R::Effect: Clone,
    NavState: Clone,
    F: FnMut(&NavState, &R::State, &[R::Effect]) -> NavState,
{
    let store = Store::new(reducer, initial_state.clone());
    let mut navigation = initial_navigation.clone();
    let mut steps = Vec::with_capacity(inputs.len());
    for (label, input) in inputs {
        let expected = execute_step(&store, &input, &mut navigation, &mut next_navigation);
        steps.push(GoldenStep {
            label,
            input,
            expected,
        });
    }
    GoldenSequence {
        schema_version: GOLDEN_SCHEMA_VERSION,
        name: name.into(),
        description,
        initial_state,
        initial_navigation,
        steps,
    }
}
