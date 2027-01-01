use aid_mvvm_core::{ApiResponse, EffectId};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::config::SampleConfig;
use crate::engine::SampleClientCore;
use crate::types::{
    AppDispatchOutcome, AppNavigationState, AppSnapshot, SampleError, SampleEvent, SampleState,
};

/// Golden conformance sequence for the sample client core.
///
/// This is the existing core golden format (schema version 1) plus one
/// extra top-level field, `config`, because the sample app is constructed
/// from a [`SampleConfig`] and its initial state is determined by that
/// config. All other fields match the core golden format.
#[derive(Debug, Deserialize)]
pub struct ConformanceSequence {
    pub schema_version: u32,
    pub name: String,
    #[serde(default)]
    pub description: Option<String>,
    pub config: SampleConfig,
    pub initial_state: SampleState,
    pub initial_navigation: AppNavigationState,
    pub steps: Vec<ConformanceStep>,
}

#[derive(Debug, Deserialize)]
pub struct ConformanceStep {
    #[serde(default)]
    pub label: Option<String>,
    pub input: ConformanceInput,
    /// Expected outcome recorded in a golden file. Ignored when recording.
    pub expected: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ConformanceInput {
    Event {
        event: SampleEvent,
    },
    EffectResult {
        effect_id: EffectId,
        event: SampleEvent,
    },
    ApiResponse {
        effect_id: EffectId,
        response: ApiResponse,
    },
    CloseScreen,
}

fn value_of<T: Serialize>(value: &T) -> Result<Value, String> {
    serde_json::to_value(value).map_err(|error| error.to_string())
}

fn outcome_to_json(outcome: &AppDispatchOutcome) -> Result<Value, String> {
    let mut object = Map::new();
    object.insert("state".to_string(), value_of(&outcome.snapshot.state)?);
    object.insert("effects".to_string(), value_of(&outcome.effects)?);
    if !outcome.cancelled_effects.is_empty() {
        object.insert(
            "cancelled_effects".to_string(),
            value_of(&outcome.cancelled_effects)?,
        );
    }
    object.insert(
        "navigation".to_string(),
        value_of(&outcome.snapshot.state.navigation)?,
    );
    object.insert("ignored".to_string(), Value::Bool(outcome.ignored));
    object.insert("queued".to_string(), Value::Bool(outcome.queued));
    Ok(Value::Object(object))
}

fn error_to_json(core: &SampleClientCore, error: &SampleError) -> Result<Value, String> {
    let snapshot: AppSnapshot = core.snapshot();
    let mut object = Map::new();
    object.insert("state".to_string(), value_of(&snapshot.state)?);
    object.insert("effects".to_string(), Value::Array(Vec::new()));
    object.insert(
        "navigation".to_string(),
        value_of(&snapshot.state.navigation)?,
    );
    object.insert("ignored".to_string(), Value::Bool(false));
    object.insert("queued".to_string(), Value::Bool(false));
    let mut error_object = Map::new();
    error_object.insert("kind".to_string(), Value::String("reducer".to_string()));
    error_object.insert("error".to_string(), value_of(error)?);
    object.insert("error".to_string(), Value::Object(error_object));
    Ok(Value::Object(object))
}

fn execute_step(core: &SampleClientCore, input: &ConformanceInput) -> Result<Value, String> {
    match input {
        ConformanceInput::Event { event } => match core.dispatch(event.clone()) {
            Ok(outcome) => outcome_to_json(&outcome),
            Err(error) => error_to_json(core, &error),
        },
        ConformanceInput::EffectResult { effect_id, event } => {
            match core.submit_effect_result(effect_id, event.clone()) {
                Ok(outcome) => outcome_to_json(&outcome),
                Err(error) => error_to_json(core, &error),
            }
        }
        ConformanceInput::ApiResponse {
            effect_id,
            response,
        } => match core.submit_api_response(effect_id, response.clone()) {
            Ok(outcome) => outcome_to_json(&outcome),
            Err(error) => error_to_json(core, &error),
        },
        ConformanceInput::CloseScreen => {
            let cancelled_effects = core.close();
            let outcome = AppDispatchOutcome {
                snapshot: core.snapshot(),
                effects: Vec::new(),
                cancelled_effects,
                ignored: false,
                queued: false,
                later_errors: Vec::new(),
                effect_schedules: Vec::new(),
                priority_changes: Vec::new(),
            };
            outcome_to_json(&outcome)
        }
    }
}

/// Replay a golden sequence JSON string through a native
/// [`SampleClientCore`] and return the recorded outcomes as a
/// pretty-printed JSON string in the same golden format.
pub fn replay(sequence_json: &str) -> Result<String, String> {
    let sequence: ConformanceSequence =
        serde_json::from_str(sequence_json).map_err(|error| error.to_string())?;

    if sequence.schema_version != 1 {
        return Err(format!(
            "unsupported schema_version: {} (expected 1)",
            sequence.schema_version
        ));
    }

    let core = SampleClientCore::new(sequence.config.clone()).map_err(|error| error.to_string())?;

    let snapshot = core.snapshot();
    if snapshot.state != sequence.initial_state {
        return Err(format!(
            "initial state mismatch: constructed state differs from initial_state in sequence '{}'",
            sequence.name
        ));
    }
    if core.navigation_state() != sequence.initial_navigation {
        return Err(format!(
            "initial navigation mismatch: constructed navigation differs from initial_navigation in sequence '{}'",
            sequence.name
        ));
    }

    let mut recorded_steps: Vec<Value> = Vec::new();
    for step in &sequence.steps {
        let recorded = execute_step(&core, &step.input)?;
        let mut step_object = Map::new();
        if let Some(label) = &step.label {
            step_object.insert("label".to_string(), Value::String(label.clone()));
        }
        step_object.insert("input".to_string(), value_of(&step.input)?);
        step_object.insert("expected".to_string(), recorded);
        recorded_steps.push(Value::Object(step_object));
    }

    let mut output = Map::new();
    output.insert(
        "schema_version".to_string(),
        Value::Number(sequence.schema_version.into()),
    );
    output.insert("name".to_string(), Value::String(sequence.name.clone()));
    if let Some(description) = &sequence.description {
        output.insert(
            "description".to_string(),
            Value::String(description.clone()),
        );
    }
    output.insert("config".to_string(), value_of(&sequence.config)?);
    output.insert(
        "initial_state".to_string(),
        value_of(&sequence.initial_state)?,
    );
    output.insert(
        "initial_navigation".to_string(),
        value_of(&sequence.initial_navigation)?,
    );
    output.insert("steps".to_string(), Value::Array(recorded_steps));

    let mut rendered =
        serde_json::to_string_pretty(&Value::Object(output)).map_err(|error| error.to_string())?;
    rendered.push('\n');
    Ok(rendered)
}
