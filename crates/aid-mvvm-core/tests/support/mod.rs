#![allow(dead_code)]

use aid_mvvm_core::effect::{EffectId, HasEffectId};
use aid_mvvm_core::reducer::{Reducer, Transition};
use aid_mvvm_core::testing::{GoldenInput, GoldenSequence, record_golden_sequence};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

pub fn effect_id(value: &str) -> EffectId {
    EffectId::new(value).unwrap_or(EffectId {
        value: value.to_string(),
    })
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SampleState {
    pub status: LoadStatus,
    pub items: Vec<String>,
    pub selected_item: Option<String>,
    pub last_error: Option<String>,
}

impl SampleState {
    pub fn initial() -> Self {
        Self {
            status: LoadStatus::Idle,
            items: Vec::new(),
            selected_item: None,
            last_error: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum LoadStatus {
    Idle,
    Loading,
    Loaded,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SampleEvent {
    RequestLoad { effect_id: String, query: String },
    LoadSucceeded { items: Vec<String> },
    LoadFailed { reason: String },
    SelectItem { item: String },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SampleEffect {
    FetchItems { effect_id: EffectId, query: String },
}

impl HasEffectId for SampleEffect {
    fn effect_id(&self) -> &EffectId {
        match self {
            SampleEffect::FetchItems { effect_id, .. } => effect_id,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SampleError {
    EmptyQuery,
    UnknownItem { item: String },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SampleRoute {
    List,
    Detail { item: String },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SampleNavigation {
    pub current: SampleRoute,
    pub stack_depth: u32,
}

impl SampleNavigation {
    pub fn initial() -> Self {
        Self {
            current: SampleRoute::List,
            stack_depth: 1,
        }
    }
}

pub struct SampleReducer;

impl Reducer for SampleReducer {
    type State = SampleState;
    type Event = SampleEvent;
    type Effect = SampleEffect;
    type Error = SampleError;

    fn reduce(
        &self,
        state: &Self::State,
        event: Self::Event,
    ) -> Result<Transition<Self::State, Self::Effect>, Self::Error> {
        let mut next = state.clone();
        match event {
            SampleEvent::RequestLoad {
                effect_id: raw_id,
                query,
            } => {
                if query.trim().is_empty() {
                    return Err(SampleError::EmptyQuery);
                }
                next.status = LoadStatus::Loading;
                next.last_error = None;
                Ok(Transition {
                    state: next,
                    effects: vec![SampleEffect::FetchItems {
                        effect_id: effect_id(&raw_id),
                        query,
                    }],
                })
            }
            SampleEvent::LoadSucceeded { items } => {
                next.status = LoadStatus::Loaded;
                next.items = items;
                next.last_error = None;
                Ok(Transition {
                    state: next,
                    effects: Vec::new(),
                })
            }
            SampleEvent::LoadFailed { reason } => {
                next.status = LoadStatus::Failed;
                next.last_error = Some(reason);
                Ok(Transition {
                    state: next,
                    effects: Vec::new(),
                })
            }
            SampleEvent::SelectItem { item } => {
                if !state.items.contains(&item) {
                    return Err(SampleError::UnknownItem { item });
                }
                next.selected_item = Some(item);
                Ok(Transition {
                    state: next,
                    effects: Vec::new(),
                })
            }
        }
    }
}

pub fn next_navigation(
    _nav: &SampleNavigation,
    state: &SampleState,
    _effects: &[SampleEffect],
) -> SampleNavigation {
    match &state.selected_item {
        Some(item) => SampleNavigation {
            current: SampleRoute::Detail { item: item.clone() },
            stack_depth: 2,
        },
        None => SampleNavigation::initial(),
    }
}

pub fn fixtures_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("fixtures/golden")
}

fn build_sequence(
    name: &str,
    description: &str,
    inputs: Vec<(Option<String>, GoldenInput<SampleEvent>)>,
) -> GoldenSequence<SampleState, SampleEvent, SampleEffect, SampleNavigation, SampleError> {
    record_golden_sequence(
        SampleReducer,
        name,
        Some(description.to_string()),
        SampleState::initial(),
        SampleNavigation::initial(),
        inputs,
        next_navigation,
    )
}

pub fn build_success_load_sequence()
-> GoldenSequence<SampleState, SampleEvent, SampleEffect, SampleNavigation, SampleError> {
    build_sequence(
        "success_load_sequence",
        "Successful load followed by selecting an item.",
        vec![
            (
                Some("request load".to_string()),
                GoldenInput::Event {
                    event: SampleEvent::RequestLoad {
                        effect_id: "eff-load-1".to_string(),
                        query: "alpha".to_string(),
                    },
                },
            ),
            (
                Some("load succeeds".to_string()),
                GoldenInput::EffectResult {
                    effect_id: effect_id("eff-load-1"),
                    event: SampleEvent::LoadSucceeded {
                        items: vec!["item-1".to_string(), "item-2".to_string()],
                    },
                },
            ),
            (
                Some("select item".to_string()),
                GoldenInput::Event {
                    event: SampleEvent::SelectItem {
                        item: "item-2".to_string(),
                    },
                },
            ),
        ],
    )
}

pub fn build_typed_failure_sequence()
-> GoldenSequence<SampleState, SampleEvent, SampleEffect, SampleNavigation, SampleError> {
    build_sequence(
        "typed_failure_sequence",
        "Reducer and core errors are recorded as typed errors.",
        vec![
            (
                Some("empty query".to_string()),
                GoldenInput::Event {
                    event: SampleEvent::RequestLoad {
                        effect_id: "eff-1".to_string(),
                        query: String::new(),
                    },
                },
            ),
            (
                Some("request load".to_string()),
                GoldenInput::Event {
                    event: SampleEvent::RequestLoad {
                        effect_id: "eff-1".to_string(),
                        query: "alpha".to_string(),
                    },
                },
            ),
            (
                Some("duplicate effect id".to_string()),
                GoldenInput::Event {
                    event: SampleEvent::RequestLoad {
                        effect_id: "eff-1".to_string(),
                        query: "beta".to_string(),
                    },
                },
            ),
            (
                Some("unknown item".to_string()),
                GoldenInput::Event {
                    event: SampleEvent::SelectItem {
                        item: "missing".to_string(),
                    },
                },
            ),
        ],
    )
}

pub fn build_stale_and_duplicate_effects_sequence()
-> GoldenSequence<SampleState, SampleEvent, SampleEffect, SampleNavigation, SampleError> {
    build_sequence(
        "stale_and_duplicate_effects_sequence",
        "Duplicate and late effect results are ignored.",
        vec![
            (
                Some("request load".to_string()),
                GoldenInput::Event {
                    event: SampleEvent::RequestLoad {
                        effect_id: "eff-1".to_string(),
                        query: "alpha".to_string(),
                    },
                },
            ),
            (
                Some("load succeeds".to_string()),
                GoldenInput::EffectResult {
                    effect_id: effect_id("eff-1"),
                    event: SampleEvent::LoadSucceeded {
                        items: vec!["a".to_string()],
                    },
                },
            ),
            (
                Some("duplicate result".to_string()),
                GoldenInput::EffectResult {
                    effect_id: effect_id("eff-1"),
                    event: SampleEvent::LoadSucceeded {
                        items: vec!["duplicate".to_string()],
                    },
                },
            ),
            (
                Some("request second load".to_string()),
                GoldenInput::Event {
                    event: SampleEvent::RequestLoad {
                        effect_id: "eff-2".to_string(),
                        query: "beta".to_string(),
                    },
                },
            ),
            (Some("close screen".to_string()), GoldenInput::CloseScreen),
            (
                Some("late result".to_string()),
                GoldenInput::EffectResult {
                    effect_id: effect_id("eff-2"),
                    event: SampleEvent::LoadSucceeded {
                        items: vec!["late".to_string()],
                    },
                },
            ),
        ],
    )
}
