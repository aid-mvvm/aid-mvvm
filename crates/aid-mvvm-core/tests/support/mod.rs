#![allow(dead_code)]

use aid_mvvm_core::effect::{
    EffectId, EffectPriority, EffectPriorityChange, EffectSchedule, HasEffectId, ScreenId,
};
use aid_mvvm_core::reducer::{Reducer, Transition};
use aid_mvvm_core::testing::{GoldenInput, GoldenSequence, record_golden_sequence};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

pub fn effect_id(value: &str) -> EffectId {
    EffectId::new(value).unwrap_or(EffectId {
        value: value.to_string(),
    })
}

pub fn screen_id(value: &str) -> ScreenId {
    ScreenId::new(value).unwrap_or(ScreenId {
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
                Ok(Transition::new(
                    next,
                    vec![SampleEffect::FetchItems {
                        effect_id: effect_id(&raw_id),
                        query,
                    }],
                ))
            }
            SampleEvent::LoadSucceeded { items } => {
                next.status = LoadStatus::Loaded;
                next.items = items;
                next.last_error = None;
                Ok(Transition::new(next, Vec::new()))
            }
            SampleEvent::LoadFailed { reason } => {
                next.status = LoadStatus::Failed;
                next.last_error = Some(reason);
                Ok(Transition::new(next, Vec::new()))
            }
            SampleEvent::SelectItem { item } => {
                if !state.items.contains(&item) {
                    return Err(SampleError::UnknownItem { item });
                }
                next.selected_item = Some(item);
                Ok(Transition::new(next, Vec::new()))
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

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SchedulingState {
    pub items: Vec<String>,
    pub last_query: Option<String>,
    pub last_error: Option<String>,
}

impl SchedulingState {
    pub fn initial() -> Self {
        Self {
            items: Vec::new(),
            last_query: None,
            last_error: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LoadSpec {
    pub effect_id: String,
    pub query: String,
    #[serde(default)]
    pub priority: EffectPriority,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub screen_id: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub prerequisite_effect_ids: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SchedulingEvent {
    RequestLoad {
        effect_id: String,
        query: String,
        #[serde(default)]
        priority: EffectPriority,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        screen_id: Option<String>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        prerequisite_effect_ids: Vec<String>,
    },
    BatchLoad {
        specs: Vec<LoadSpec>,
    },
    LoadSucceeded {
        items: Vec<String>,
    },
    LoadFailed {
        reason: String,
    },
    CancelEffect {
        effect_id: String,
    },
    PromoteEffect {
        effect_id: String,
        priority: EffectPriority,
        #[serde(default)]
        clear_prerequisites: bool,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SchedulingEffect {
    FetchItems {
        effect_id: EffectId,
        query: String,
        schedule: EffectSchedule,
    },
}

impl HasEffectId for SchedulingEffect {
    fn effect_id(&self) -> &EffectId {
        match self {
            SchedulingEffect::FetchItems { effect_id, .. } => effect_id,
        }
    }

    fn effect_schedule(&self) -> EffectSchedule {
        match self {
            SchedulingEffect::FetchItems { schedule, .. } => schedule.clone(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SchedulingError {
    EmptyQuery,
}

fn scheduling_schedule(
    priority: EffectPriority,
    screen_id_value: Option<String>,
    prerequisite_effect_ids: Vec<String>,
) -> EffectSchedule {
    let mut schedule = EffectSchedule::new(priority)
        .with_prerequisites(prerequisite_effect_ids.into_iter().map(|id| effect_id(&id)));
    if let Some(screen) = screen_id_value {
        schedule = schedule.with_screen_id(screen_id(&screen));
    }
    schedule
}

pub struct SchedulingReducer;

impl Reducer for SchedulingReducer {
    type State = SchedulingState;
    type Event = SchedulingEvent;
    type Effect = SchedulingEffect;
    type Error = SchedulingError;

    fn reduce(
        &self,
        state: &Self::State,
        event: Self::Event,
    ) -> Result<Transition<Self::State, Self::Effect>, Self::Error> {
        let mut next = state.clone();
        match event {
            SchedulingEvent::RequestLoad {
                effect_id: raw_id,
                query,
                priority,
                screen_id,
                prerequisite_effect_ids,
            } => {
                if query.trim().is_empty() {
                    return Err(SchedulingError::EmptyQuery);
                }
                next.last_query = Some(query.clone());
                next.last_error = None;
                Ok(Transition::new(
                    next,
                    vec![SchedulingEffect::FetchItems {
                        effect_id: effect_id(&raw_id),
                        query,
                        schedule: scheduling_schedule(priority, screen_id, prerequisite_effect_ids),
                    }],
                ))
            }
            SchedulingEvent::BatchLoad { specs } => {
                if specs.iter().any(|spec| spec.query.trim().is_empty()) {
                    return Err(SchedulingError::EmptyQuery);
                }
                if let Some(last) = specs.last() {
                    next.last_query = Some(last.query.clone());
                }
                let effects = specs
                    .into_iter()
                    .map(|spec| SchedulingEffect::FetchItems {
                        effect_id: effect_id(&spec.effect_id),
                        query: spec.query,
                        schedule: scheduling_schedule(
                            spec.priority,
                            spec.screen_id,
                            spec.prerequisite_effect_ids,
                        ),
                    })
                    .collect();
                Ok(Transition::new(next, effects))
            }
            SchedulingEvent::LoadSucceeded { items } => {
                next.items = items;
                next.last_error = None;
                Ok(Transition::new(next, Vec::new()))
            }
            SchedulingEvent::LoadFailed { reason } => {
                next.last_error = Some(reason);
                Ok(Transition::new(next, Vec::new()))
            }
            SchedulingEvent::CancelEffect { effect_id: raw_id } => {
                Ok(Transition::new(next, Vec::new())
                    .with_cancelled_effects(vec![effect_id(&raw_id)]))
            }
            SchedulingEvent::PromoteEffect {
                effect_id: raw_id,
                priority,
                clear_prerequisites,
            } => Ok(
                Transition::new(next, Vec::new()).with_priority_changes(vec![
                    EffectPriorityChange {
                        effect_id: effect_id(&raw_id),
                        priority,
                        clear_prerequisites,
                    },
                ]),
            ),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SchedulingNavigation {
    pub last_query: Option<String>,
    pub stack_depth: u32,
}

impl SchedulingNavigation {
    pub fn initial() -> Self {
        Self {
            last_query: None,
            stack_depth: 1,
        }
    }
}

pub fn next_scheduling_navigation(
    _nav: &SchedulingNavigation,
    state: &SchedulingState,
    _effects: &[SchedulingEffect],
) -> SchedulingNavigation {
    SchedulingNavigation {
        last_query: state.last_query.clone(),
        stack_depth: 1,
    }
}

pub fn build_effect_scheduling_sequence() -> GoldenSequence<
    SchedulingState,
    SchedulingEvent,
    SchedulingEffect,
    SchedulingNavigation,
    SchedulingError,
> {
    record_golden_sequence(
        SchedulingReducer,
        "effect_scheduling_sequence",
        Some(
            "Priority ordering, cancellation, promotion, and stale cancelled results.".to_string(),
        ),
        SchedulingState::initial(),
        SchedulingNavigation::initial(),
        vec![
            (
                Some("batch load".to_string()),
                GoldenInput::Event {
                    event: SchedulingEvent::BatchLoad {
                        specs: vec![
                            LoadSpec {
                                effect_id: "eff-bg".to_string(),
                                query: "bg".to_string(),
                                priority: EffectPriority::Background,
                                screen_id: Some("screen-1".to_string()),
                                prerequisite_effect_ids: vec!["eff-high".to_string()],
                            },
                            LoadSpec {
                                effect_id: "eff-normal".to_string(),
                                query: "normal".to_string(),
                                priority: EffectPriority::Normal,
                                screen_id: Some("screen-1".to_string()),
                                prerequisite_effect_ids: vec!["eff-high".to_string()],
                            },
                            LoadSpec {
                                effect_id: "eff-high".to_string(),
                                query: "high".to_string(),
                                priority: EffectPriority::High,
                                screen_id: Some("screen-1".to_string()),
                                prerequisite_effect_ids: Vec::new(),
                            },
                        ],
                    },
                },
            ),
            (
                Some("promote normal".to_string()),
                GoldenInput::Event {
                    event: SchedulingEvent::PromoteEffect {
                        effect_id: "eff-normal".to_string(),
                        priority: EffectPriority::High,
                        clear_prerequisites: true,
                    },
                },
            ),
            (
                Some("cancel background".to_string()),
                GoldenInput::Event {
                    event: SchedulingEvent::CancelEffect {
                        effect_id: "eff-bg".to_string(),
                    },
                },
            ),
            (
                Some("high succeeds".to_string()),
                GoldenInput::EffectResult {
                    effect_id: effect_id("eff-high"),
                    event: SchedulingEvent::LoadSucceeded {
                        items: vec!["a".to_string(), "b".to_string()],
                    },
                },
            ),
            (
                Some("late background result".to_string()),
                GoldenInput::EffectResult {
                    effect_id: effect_id("eff-bg"),
                    event: SchedulingEvent::LoadSucceeded {
                        items: vec!["late".to_string()],
                    },
                },
            ),
            (
                Some("duplicate high result".to_string()),
                GoldenInput::EffectResult {
                    effect_id: effect_id("eff-high"),
                    event: SchedulingEvent::LoadSucceeded {
                        items: vec!["duplicate".to_string()],
                    },
                },
            ),
        ],
        next_scheduling_navigation,
    )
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
