use aid_mvvm_core::{ApiResponse, EffectId};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::{Path, PathBuf};

use crate::config::SampleConfig;
use crate::features::items::{
    ItemsClientCore, ItemsDispatchOutcome, ItemsEffect, ItemsError, ItemsEvent,
    ItemsNavigationState, ItemsState,
};

#[derive(Debug, Deserialize)]
pub struct ItemsConformanceSequence {
    pub schema_version: u32,
    pub name: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub config: Option<SampleConfig>,
    pub initial_state: ItemsState,
    pub initial_navigation: ItemsNavigationState,
    pub steps: Vec<ItemsConformanceStep>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ItemsConformanceStep {
    #[serde(default)]
    pub label: Option<String>,
    pub input: ItemsConformanceInput,
    pub expected: ItemsExpectedOutcome,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ItemsConformanceInput {
    Event {
        event: ItemsEvent,
    },
    EffectResult {
        effect_id: EffectId,
        event: ItemsEvent,
    },
    ApiResponse {
        effect_id: EffectId,
        response: ApiResponse,
    },
    CloseScreen,
    SaveTabs,
    RestoreSavedTabs,
    DispatchWithObserver {
        event: ItemsEvent,
        queued_event: ItemsEvent,
    },
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ItemsExpectedOutcome {
    pub state: ItemsState,
    pub effects: Vec<ItemsEffect>,
    #[serde(default)]
    pub cancelled_effects: Vec<aid_mvvm_core::CancelEffect>,
    pub navigation: ItemsNavigationState,
    #[serde(default)]
    pub ignored: bool,
    #[serde(default)]
    pub queued: Option<bool>,
    #[serde(default)]
    pub error: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub saved_tabs: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub observer_queued: Option<bool>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub effect_schedules: Vec<aid_mvvm_core::EffectMetadata>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub priority_changes: Vec<aid_mvvm_core::EffectPriorityChange>,
}

#[derive(Debug, Clone, PartialEq)]
struct ActualOutcome {
    state: ItemsState,
    effects: Vec<ItemsEffect>,
    cancelled_effects: Vec<aid_mvvm_core::CancelEffect>,
    navigation: ItemsNavigationState,
    ignored: bool,
    queued: bool,
    error: Option<Value>,
    saved_tabs: Option<String>,
    observer_queued: Option<bool>,
    effect_schedules: Vec<aid_mvvm_core::EffectMetadata>,
    priority_changes: Vec<aid_mvvm_core::EffectPriorityChange>,
}

fn has_non_default_schedule(schedules: &[aid_mvvm_core::EffectMetadata]) -> bool {
    schedules
        .iter()
        .any(|schedule| !schedule.is_default_schedule())
}

fn default_config() -> SampleConfig {
    SampleConfig {
        api_base_url: "https://example.test".to_owned(),
        environment: "test".to_owned(),
        max_items: 10,
    }
}

fn error_value(error: &ItemsError) -> Result<Value, String> {
    let mut object = serde_json::Map::new();
    object.insert("kind".to_string(), Value::String("reducer".to_string()));
    object.insert(
        "error".to_string(),
        serde_json::to_value(error).map_err(|e| e.to_string())?,
    );
    Ok(Value::Object(object))
}

fn outcome_from_dispatch(outcome: ItemsDispatchOutcome) -> ActualOutcome {
    let navigation = outcome.snapshot.state.navigation.clone();
    ActualOutcome {
        state: outcome.snapshot.state,
        effects: outcome.effects,
        cancelled_effects: outcome.cancelled_effects,
        navigation,
        ignored: outcome.ignored,
        queued: outcome.queued,
        error: None,
        saved_tabs: None,
        observer_queued: None,
        effect_schedules: outcome.effect_schedules,
        priority_changes: outcome.priority_changes,
    }
}

fn error_outcome(core: &ItemsClientCore, error: &ItemsError) -> Result<ActualOutcome, String> {
    let snapshot = core.snapshot();
    let navigation = snapshot.state.navigation.clone();
    Ok(ActualOutcome {
        state: snapshot.state,
        effects: Vec::new(),
        cancelled_effects: Vec::new(),
        navigation,
        ignored: false,
        queued: false,
        error: Some(error_value(error)?),
        saved_tabs: None,
        observer_queued: None,
        effect_schedules: Vec::new(),
        priority_changes: Vec::new(),
    })
}

fn outcome_or_error(
    core: &ItemsClientCore,
    dispatched: Result<ItemsDispatchOutcome, ItemsError>,
) -> Result<ActualOutcome, String> {
    match dispatched {
        Ok(outcome) => Ok(outcome_from_dispatch(outcome)),
        Err(error) => error_outcome(core, &error),
    }
}

fn close_screen_outcome(core: &ItemsClientCore) -> ActualOutcome {
    let (cancelled, snapshot) = (core.close(), core.snapshot());
    let navigation = snapshot.state.navigation.clone();
    ActualOutcome {
        state: snapshot.state,
        effects: Vec::new(),
        cancelled_effects: cancelled,
        navigation,
        ignored: false,
        queued: false,
        error: None,
        saved_tabs: None,
        observer_queued: None,
        effect_schedules: Vec::new(),
        priority_changes: Vec::new(),
    }
}

fn save_tabs_outcome(
    core: &ItemsClientCore,
    saved: &mut Option<String>,
) -> Result<ActualOutcome, String> {
    match core.save_tabs() {
        Ok(json) => {
            let snapshot = core.snapshot();
            let navigation = snapshot.state.navigation.clone();
            *saved = Some(json.clone());
            Ok(ActualOutcome {
                state: snapshot.state,
                effects: Vec::new(),
                cancelled_effects: Vec::new(),
                navigation,
                ignored: false,
                queued: false,
                error: None,
                saved_tabs: Some(json),
                observer_queued: None,
                effect_schedules: Vec::new(),
                priority_changes: Vec::new(),
            })
        }
        Err(error) => error_outcome(core, &error),
    }
}

fn execute_step(
    core: &ItemsClientCore,
    input: &ItemsConformanceInput,
    saved: &mut Option<String>,
) -> Result<ActualOutcome, String> {
    use ItemsConformanceInput as Input;

    match input {
        Input::CloseScreen => Ok(close_screen_outcome(core)),
        Input::SaveTabs => save_tabs_outcome(core, saved),
        Input::RestoreSavedTabs => {
            let Some(json) = saved.clone() else {
                return Err("restore_saved_tabs requires a previous save_tabs".to_string());
            };
            outcome_or_error(core, core.dispatch(ItemsEvent::RestoreTabs { json }))
        }
        Input::Event { event } => outcome_or_error(core, core.dispatch(event.clone())),
        Input::EffectResult { effect_id, event } => {
            outcome_or_error(core, core.submit_effect_result(effect_id, event.clone()))
        }
        Input::ApiResponse {
            effect_id: target_id,
            response: payload,
        } => outcome_or_error(core, core.submit_api_response(target_id, payload.clone())),
        Input::DispatchWithObserver {
            event,
            queued_event,
        } => {
            let (outer, inner) = core.dispatch_with_observer(event.clone(), queued_event.clone());
            if let Some(Err(error)) = &inner {
                return Err(format!(
                    "dispatch_with_observer inner dispatch failed: {error}"
                ));
            }
            let mut actual = outcome_or_error(core, outer)?;
            actual.observer_queued = match inner {
                Some(Ok(queued)) => Some(queued),
                Some(Err(_)) => Some(false),
                None => Some(false),
            };
            Ok(actual)
        }
    }
}

fn expected_from_actual(actual: ActualOutcome) -> ItemsExpectedOutcome {
    let effect_schedules = if has_non_default_schedule(&actual.effect_schedules) {
        actual.effect_schedules
    } else {
        Vec::new()
    };
    ItemsExpectedOutcome {
        state: actual.state,
        effects: actual.effects,
        cancelled_effects: actual.cancelled_effects,
        navigation: actual.navigation,
        ignored: actual.ignored,
        queued: Some(actual.queued),
        error: actual.error,
        saved_tabs: actual.saved_tabs,
        observer_queued: actual.observer_queued,
        effect_schedules,
        priority_changes: actual.priority_changes,
    }
}

pub(crate) struct ItemsRecorder {
    core: ItemsClientCore,
    saved: Option<String>,
    steps: Vec<Value>,
    initial_state: ItemsState,
    initial_navigation: ItemsNavigationState,
}

impl ItemsRecorder {
    pub(crate) fn new() -> Result<Self, String> {
        let core = ItemsClientCore::new(default_config())
            .map_err(|e| format!("failed to construct ItemsClientCore: {e}"))?;
        let snapshot = core.snapshot();
        let initial_navigation = core.navigation_state();
        Ok(Self {
            core,
            saved: None,
            steps: Vec::new(),
            initial_state: snapshot.state.clone(),
            initial_navigation,
        })
    }

    pub(crate) fn push(
        &mut self,
        label: &str,
        input: ItemsConformanceInput,
    ) -> Result<Value, String> {
        let actual = execute_step(&self.core, &input, &mut self.saved)?;
        let expected = expected_from_actual(actual);
        let expected_json = serde_json::to_value(&expected)
            .map_err(|e| format!("failed to serialize expected outcome: {e}"))?;
        let step = serde_json::json!({
            "label": label,
            "input": input,
            "expected": expected_json,
        });
        self.steps.push(step);
        Ok(expected_json)
    }

    pub(crate) fn len(&self) -> usize {
        self.steps.len()
    }

    #[allow(dead_code)]
    pub(crate) fn state(&self) -> crate::ItemsState {
        self.core.snapshot().state
    }

    pub(crate) fn into_document(self) -> Result<Value, String> {
        Ok(serde_json::json!({
            "schema_version": 1,
            "name": "demo_tour",
            "description": "A shared guided tour of the items sample, covering loading, navigation, modals, deep links, errors, stale results, and desktop document tabs.",
            "config": default_config(),
            "initial_state": self.initial_state,
            "initial_navigation": self.initial_navigation,
            "steps": self.steps,
        }))
    }
}

pub fn record(
    config: Option<SampleConfig>,
    inputs: &[ItemsConformanceInput],
) -> Result<Value, String> {
    let config = config.unwrap_or_else(default_config);
    let core = ItemsClientCore::new(config)
        .map_err(|e| format!("failed to construct ItemsClientCore: {e}"))?;
    let initial_state = core.snapshot().state.clone();
    let initial_navigation = core.navigation_state();
    let mut saved_tabs: Option<String> = None;
    let mut steps = Vec::new();
    for input in inputs {
        let actual = execute_step(&core, input, &mut saved_tabs)?;
        steps.push(serde_json::json!({
            "label": Value::Null,
            "input": input,
            "expected": expected_from_actual(actual),
        }));
    }
    Ok(serde_json::json!({
        "schema_version": 1,
        "name": "recorded",
        "initial_state": initial_state,
        "initial_navigation": initial_navigation,
        "steps": steps,
    }))
}

fn differing_fields(actual: &ActualOutcome, expected: &ItemsExpectedOutcome) -> Vec<String> {
    let mut fields = Vec::new();
    if actual.state != expected.state {
        fields.push("state".to_string());
    }
    if actual.effects != expected.effects {
        fields.push("effects".to_string());
    }
    if actual.cancelled_effects != expected.cancelled_effects {
        fields.push("cancelled_effects".to_string());
    }
    if actual.navigation != expected.navigation {
        fields.push("navigation".to_string());
    }
    if actual.ignored != expected.ignored {
        fields.push("ignored".to_string());
    }
    match expected.queued {
        Some(wanted) if actual.queued != wanted => fields.push("queued".to_string()),
        _ => {}
    }
    if actual.error != expected.error {
        fields.push("error".to_string());
    }
    if actual.saved_tabs != expected.saved_tabs {
        fields.push("saved_tabs".to_string());
    }
    if actual.observer_queued != expected.observer_queued {
        fields.push("observer_queued".to_string());
    }
    if (!expected.effect_schedules.is_empty() || has_non_default_schedule(&actual.effect_schedules))
        && actual.effect_schedules != expected.effect_schedules
    {
        fields.push("effect_schedules".to_string());
    }
    if (!expected.priority_changes.is_empty() || !actual.priority_changes.is_empty())
        && actual.priority_changes != expected.priority_changes
    {
        fields.push("priority_changes".to_string());
    }
    fields
}

/// Replay a schema version 1 items fixture. `source` names the fixture
/// in error messages. Never rewrites the fixture.
pub fn replay(sequence_json: &str, source: &str) -> Result<(), String> {
    let sequence: ItemsConformanceSequence = serde_json::from_str(sequence_json)
        .map_err(|e| format!("{source}: failed to parse fixture: {e}"))?;
    if sequence.schema_version != 1 {
        return Err(format!(
            "{source}: unsupported schema_version: {} (expected 1)",
            sequence.schema_version
        ));
    }
    let config = sequence.config.clone().unwrap_or_else(default_config);
    let core = ItemsClientCore::new(config)
        .map_err(|e| format!("{source}: failed to construct ItemsClientCore: {e}"))?;
    let snapshot = core.snapshot();
    if snapshot.state != sequence.initial_state {
        return Err(format!(
            "{source}: initial state mismatch in sequence '{}'",
            sequence.name
        ));
    }
    if core.navigation_state() != sequence.initial_navigation {
        return Err(format!(
            "{source}: initial navigation mismatch in sequence '{}'",
            sequence.name
        ));
    }
    let mut saved_tabs: Option<String> = None;
    for (index, step) in sequence.steps.iter().enumerate() {
        let actual = execute_step(&core, &step.input, &mut saved_tabs)?;
        let fields = differing_fields(&actual, &step.expected);
        if !fields.is_empty() {
            return Err(format!(
                "{source}: step {index} ({:?}) in sequence '{}' differs in fields {fields:?}: expected state {:?} effects {:?} navigation {:?} ignored {} error {:?}, actual state {:?} effects {:?} navigation {:?} ignored {} error {:?}",
                step.label,
                sequence.name,
                step.expected.state,
                step.expected.effects,
                step.expected.navigation,
                step.expected.ignored,
                step.expected.error,
                actual.state,
                actual.effects,
                actual.navigation,
                actual.ignored,
                actual.error
            ));
        }
    }
    Ok(())
}

pub fn replay_file(path: &Path) -> Result<(), String> {
    let json = std::fs::read_to_string(path)
        .map_err(|e| format!("{}: failed to read fixture: {e}", path.display()))?;
    replay(&json, &path.display().to_string())
}

/// Expand file or directory paths (directories: sorted `*.json`) and replay each.
pub fn replay_paths(paths: &[PathBuf]) -> Result<(), String> {
    let mut files: Vec<PathBuf> = Vec::new();
    for path in paths {
        if path.is_dir() {
            let mut entries: Vec<PathBuf> = std::fs::read_dir(path)
                .map_err(|e| format!("{}: failed to read directory: {e}", path.display()))?
                .filter_map(Result::ok)
                .map(|entry| entry.path())
                .filter(|p| p.extension().is_some_and(|ext| ext == "json"))
                .collect();
            entries.sort();
            files.extend(entries);
        } else {
            files.push(path.clone());
        }
    }
    if files.is_empty() {
        return Err("no fixture files found".to_string());
    }
    for file in &files {
        replay_file(file)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::items::{
        ItemsRoute, initial_navigation, navigation_from_projection, project_navigation,
    };
    use aid_mvvm_router::{
        CoordinatorId, NavigationGuard, NavigationGuardDecision, NavigationState, Route,
    };

    fn fixtures_dir() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("fixtures/items")
    }

    fn fixture_paths() -> Result<Vec<PathBuf>, Box<dyn std::error::Error>> {
        let mut paths: Vec<PathBuf> = std::fs::read_dir(fixtures_dir())?
            .filter_map(Result::ok)
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|ext| ext == "json"))
            .collect();
        paths.sort();
        Ok(paths)
    }

    #[test]
    fn native_replay_of_items_fixtures_succeeds() -> Result<(), Box<dyn std::error::Error>> {
        for path in fixture_paths()? {
            replay_file(&path)?;
        }
        Ok(())
    }

    #[test]
    fn changed_ignored_expectations_report_the_earlier_step()
    -> Result<(), Box<dyn std::error::Error>> {
        let mut path: Option<PathBuf> = None;
        for candidate in fixture_paths()? {
            let document: Value = serde_json::from_str(&std::fs::read_to_string(&candidate)?)?;
            if document["name"].as_str() == Some("list_detail_flow_sequence") {
                path = Some(candidate);
                break;
            }
        }
        let path = path.ok_or("list_detail_flow_sequence fixture not found")?;
        let mut document: Value = serde_json::from_str(&std::fs::read_to_string(&path)?)?;
        let steps = document["steps"].as_array_mut().ok_or("steps")?;
        if steps.len() < 2 {
            return Err("fixture needs at least two steps".into());
        }
        for step in steps.iter_mut().take(2) {
            step["expected"]["ignored"] = Value::Bool(true);
        }
        let mutated = serde_json::to_string(&document)?;
        match replay(&mutated, &path.display().to_string()) {
            Ok(()) => Err("changed expectation must fail".into()),
            Err(err) if err.contains("step 0") && err.contains("ignored") => Ok(()),
            Err(err) => Err(format!("unexpected error: {err}").into()),
        }
    }

    #[test]
    fn route_serialization_round_trips_for_fixture_navigations()
    -> Result<(), Box<dyn std::error::Error>> {
        for path in fixture_paths()? {
            let value: Value = serde_json::from_str(&std::fs::read_to_string(&path)?)?;
            let mut navigations: Vec<ItemsNavigationState> =
                vec![serde_json::from_value(value["initial_navigation"].clone())?];
            for step in value["steps"].as_array().ok_or("steps")? {
                navigations.push(serde_json::from_value(
                    step["expected"]["navigation"].clone(),
                )?);
            }
            for nav in navigations {
                let route = ItemsRoute::from_serialized(&nav.serialized_current)?;
                assert_eq!(route, nav.current_route, "{}", path.display());
                assert_eq!(
                    route.to_serialized(),
                    nav.serialized_current,
                    "{}",
                    path.display()
                );
            }
        }
        Ok(())
    }

    struct AllowGuard;
    struct DenyDetailGuard;
    struct RedirectDetailGuard;

    impl NavigationGuard<ItemsRoute> for AllowGuard {
        fn evaluate(
            &self,
            _: &CoordinatorId,
            _: &ItemsRoute,
            _: &NavigationState<ItemsRoute>,
        ) -> NavigationGuardDecision<ItemsRoute> {
            NavigationGuardDecision::Allow
        }
    }
    impl NavigationGuard<ItemsRoute> for DenyDetailGuard {
        fn evaluate(
            &self,
            _: &CoordinatorId,
            route: &ItemsRoute,
            _: &NavigationState<ItemsRoute>,
        ) -> NavigationGuardDecision<ItemsRoute> {
            match route {
                ItemsRoute::Detail { .. } => NavigationGuardDecision::Deny {
                    reason: "detail denied".to_string(),
                },
                _ => NavigationGuardDecision::Allow,
            }
        }
    }
    impl NavigationGuard<ItemsRoute> for RedirectDetailGuard {
        fn evaluate(
            &self,
            _: &CoordinatorId,
            route: &ItemsRoute,
            _: &NavigationState<ItemsRoute>,
        ) -> NavigationGuardDecision<ItemsRoute> {
            match route {
                ItemsRoute::Detail { .. } => NavigationGuardDecision::Redirect {
                    destination: ItemsRoute::List,
                },
                _ => NavigationGuardDecision::Allow,
            }
        }
    }

    fn find_detail_route_from_fixtures() -> Result<ItemsRoute, Box<dyn std::error::Error>> {
        for path in fixture_paths()? {
            let value: Value = serde_json::from_str(&std::fs::read_to_string(&path)?)?;
            let mut navigations = vec![value["initial_navigation"].clone()];
            for step in value["steps"].as_array().ok_or("steps")? {
                navigations.push(step["expected"]["navigation"].clone());
            }
            for nav_value in navigations {
                let serialized: aid_mvvm_router::SerializedRoute =
                    serde_json::from_value(nav_value["serialized_current"].clone())?;
                let route = ItemsRoute::from_serialized(&serialized)?;
                if matches!(route, ItemsRoute::Detail { .. }) {
                    return Ok(route);
                }
            }
        }
        Err("no detail navigation recorded in items fixtures".into())
    }

    #[test]
    fn navigation_guards_allow_deny_and_redirect_for_fixture_routes()
    -> Result<(), Box<dyn std::error::Error>> {
        // Use a serialized route recorded in a fixture as the target.
        let path = fixture_paths()?.into_iter().next().ok_or("fixture")?;
        let value: Value = serde_json::from_str(&std::fs::read_to_string(&path)?)?;
        let serialized: aid_mvvm_router::SerializedRoute =
            serde_json::from_value(value["initial_navigation"]["serialized_current"].clone())?;
        let route = ItemsRoute::from_serialized(&serialized)?;
        let detail = find_detail_route_from_fixtures()?;
        assert!(matches!(detail, ItemsRoute::Detail { .. }));
        let state: NavigationState<ItemsRoute> = initial_navigation();
        let coordinator_id = CoordinatorId::new("test")?;
        let allow = AllowGuard;
        let allowed = aid_mvvm_router::evaluate_guards(
            &coordinator_id,
            route.clone(),
            &state,
            &[&allow],
            aid_mvvm_router::DEFAULT_MAX_GUARD_REDIRECTS,
        )
        .map_err(|e| e.to_string())?;
        assert_eq!(allowed, route);
        let deny = DenyDetailGuard;
        match aid_mvvm_router::evaluate_guards(
            &coordinator_id,
            detail.clone(),
            &state,
            &[&deny],
            aid_mvvm_router::DEFAULT_MAX_GUARD_REDIRECTS,
        ) {
            Err(aid_mvvm_router::GuardError::Denied { .. }) => {}
            _ => return Err("expected detail navigation to be denied".into()),
        }
        let redirect = RedirectDetailGuard;
        let redirected = aid_mvvm_router::evaluate_guards(
            &coordinator_id,
            detail,
            &state,
            &[&redirect],
            aid_mvvm_router::DEFAULT_MAX_GUARD_REDIRECTS,
        )
        .map_err(|e| e.to_string())?;
        assert_eq!(redirected, ItemsRoute::List);
        // Re-read the recorded projection from the parsed document,
        // convert it to the internal navigation, project it back, and
        // compare the projection with the recorded one.
        let recorded = <ItemsNavigationState as serde::Deserialize>::deserialize(
            &value["initial_navigation"],
        )?;
        let internal = navigation_from_projection(&recorded)?;
        let projected = project_navigation(&internal);
        assert_eq!(projected, recorded, "{}", path.display());
        Ok(())
    }
}
