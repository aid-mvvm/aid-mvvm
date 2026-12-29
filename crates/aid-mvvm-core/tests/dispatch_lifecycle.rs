//! Integration tests for queued dispatch failures, effect result
//! completion timing, and observer-initiated screen closure.

use aid_mvvm_core::{
    ApiResponse, CoreError, EffectId, EffectTracker, HasEffectId, Reducer, Snapshot, Store,
    StoreError, Transition,
};
use serde::{Deserialize, Serialize};
#[cfg(target_arch = "wasm32")]
use std::rc::Rc;
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Debug, Clone, PartialEq, Eq)]
struct LifecycleState {
    value: i32,
}

impl LifecycleState {
    fn new() -> Self {
        Self { value: 0 }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum LifecycleEvent {
    Emit { effect_id: String },
    Set { value: i32 },
    Fail,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct LifecycleEffect {
    id: EffectId,
}

impl HasEffectId for LifecycleEffect {
    fn effect_id(&self) -> &EffectId {
        &self.id
    }
}

#[derive(Debug, Clone, Default)]
struct LifecycleReducer;

impl Reducer for LifecycleReducer {
    type State = LifecycleState;
    type Event = LifecycleEvent;
    type Effect = LifecycleEffect;
    type Error = String;

    fn reduce(
        &self,
        state: &Self::State,
        event: Self::Event,
    ) -> Result<Transition<Self::State, Self::Effect>, Self::Error> {
        match event {
            LifecycleEvent::Emit { effect_id } => {
                let id = EffectId::new(effect_id).map_err(|err| err.to_string())?;
                Ok(Transition::new(state.clone(), vec![LifecycleEffect { id }]))
            }
            LifecycleEvent::Set { value } => {
                let mut next = state.clone();
                next.value = value;
                Ok(Transition::state_only(next))
            }
            LifecycleEvent::Fail => Err("reducer failure".to_owned()),
        }
    }
}

fn emit(effect_id: &str) -> LifecycleEvent {
    LifecycleEvent::Emit {
        effect_id: effect_id.to_owned(),
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Payload {
    value: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ApiState {
    value: i32,
}

impl ApiState {
    fn new() -> Self {
        Self { value: 0 }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum ApiEvent {
    Start { effect_id: String },
    SetValue(i32),
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ApiEffect {
    id: EffectId,
}

impl HasEffectId for ApiEffect {
    fn effect_id(&self) -> &EffectId {
        &self.id
    }
}

#[derive(Debug, Clone, Default)]
struct ApiReducer;

impl Reducer for ApiReducer {
    type State = ApiState;
    type Event = ApiEvent;
    type Effect = ApiEffect;
    type Error = String;

    fn reduce(
        &self,
        state: &Self::State,
        event: Self::Event,
    ) -> Result<Transition<Self::State, Self::Effect>, Self::Error> {
        match event {
            ApiEvent::Start { effect_id } => {
                let id = EffectId::new(effect_id).map_err(|err| err.to_string())?;
                Ok(Transition::new(state.clone(), vec![ApiEffect { id }]))
            }
            ApiEvent::SetValue(value) => {
                if value == 13 {
                    return Err("reducer failure".to_owned());
                }
                let mut next = state.clone();
                next.value = value;
                Ok(Transition::state_only(next))
            }
        }
    }
}

#[derive(Debug, Clone, Default)]
struct ValueParser;

impl aid_mvvm_core::ResponseParser<ApiEvent> for ValueParser {
    fn parse_response(&self, response: &ApiResponse) -> Result<ApiEvent, CoreError> {
        let payload: Payload = response.parse_json()?;
        Ok(ApiEvent::SetValue(payload.value))
    }
}

fn response(effect_id: &str, body: Vec<u8>) -> Result<ApiResponse, Box<dyn std::error::Error>> {
    Ok(ApiResponse {
        effect_id: EffectId::new(effect_id)?,
        status: 200,
        headers: Vec::new(),
        body,
    })
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn queued_follow_up_event_that_fails_after_earlier_event_emitted_effect_keeps_committed_effect_and_reports_later_error()
-> Result<(), Box<dyn std::error::Error>> {
    let store = Arc::new(Store::new(LifecycleReducer, LifecycleState::new()));
    let dispatched = Arc::new(AtomicBool::new(false));
    let dispatched_clone = Arc::clone(&dispatched);
    let store_clone = Arc::clone(&store);
    store.add_observer(move |snapshot: &Snapshot<LifecycleState>| {
        if snapshot.revision == 1 && !dispatched_clone.load(Ordering::SeqCst) {
            dispatched_clone.store(true, Ordering::SeqCst);
            let _ = store_clone.dispatch(LifecycleEvent::Fail);
        }
    });

    let outcome = store.dispatch(emit("effect-1"))?;
    assert!(!outcome.ignored);
    assert_eq!(outcome.snapshot.revision, 1);
    assert_eq!(outcome.effects.len(), 1);
    match outcome.effects.first() {
        Some(effect) => assert_eq!(effect.effect_id().as_str(), "effect-1"),
        None => return Err("expected one emitted effect".into()),
    }
    assert_eq!(outcome.later_errors.len(), 1);
    match outcome.later_errors.first() {
        Some(StoreError::Reducer(message)) => assert_eq!(message, "reducer failure"),
        Some(other) => {
            return Err(format!("expected reducer later error, got {other:?}").into());
        }
        None => return Err("expected one later error".into()),
    }
    let active = store.active_effect_ids();
    assert_eq!(active.len(), 1);
    match active.first() {
        Some(id) => assert_eq!(id.as_str(), "effect-1"),
        None => return Err("expected emitted effect to remain active".into()),
    }
    Ok(())
}

#[cfg(target_arch = "wasm32")]
#[test]
fn queued_follow_up_event_that_fails_after_earlier_event_emitted_effect_keeps_committed_effect_and_reports_later_error()
-> Result<(), Box<dyn std::error::Error>> {
    let store = Rc::new(Store::new(LifecycleReducer, LifecycleState::new()));
    let dispatched = Arc::new(AtomicBool::new(false));
    let dispatched_clone = Arc::clone(&dispatched);
    let store_clone = Rc::clone(&store);
    store.add_observer(move |snapshot: &Snapshot<LifecycleState>| {
        if snapshot.revision == 1 && !dispatched_clone.load(Ordering::SeqCst) {
            dispatched_clone.store(true, Ordering::SeqCst);
            let _ = store_clone.dispatch(LifecycleEvent::Fail);
        }
    });

    let outcome = store.dispatch(emit("effect-1"))?;
    assert!(!outcome.ignored);
    assert_eq!(outcome.snapshot.revision, 1);
    assert_eq!(outcome.effects.len(), 1);
    match outcome.effects.first() {
        Some(effect) => assert_eq!(effect.effect_id().as_str(), "effect-1"),
        None => return Err("expected one emitted effect".into()),
    }
    assert_eq!(outcome.later_errors.len(), 1);
    match outcome.later_errors.first() {
        Some(StoreError::Reducer(message)) => assert_eq!(message, "reducer failure"),
        Some(other) => {
            return Err(format!("expected reducer later error, got {other:?}").into());
        }
        None => return Err("expected one later error".into()),
    }
    let active = store.active_effect_ids();
    assert_eq!(active.len(), 1);
    match active.first() {
        Some(id) => assert_eq!(id.as_str(), "effect-1"),
        None => return Err("expected emitted effect to remain active".into()),
    }
    Ok(())
}

#[test]
fn effect_result_whose_reducer_fails_leaves_effect_active_and_retry_succeeds()
-> Result<(), Box<dyn std::error::Error>> {
    let store = Store::new(LifecycleReducer, LifecycleState::new());
    store.dispatch(emit("effect-1"))?;

    let result = store.dispatch_effect_result(&EffectId::new("effect-1")?, LifecycleEvent::Fail);
    match result {
        Err(StoreError::Reducer(message)) => assert_eq!(message, "reducer failure"),
        Err(other) => return Err(format!("expected reducer error, got {other:?}").into()),
        Ok(_) => return Err("expected reducer error, got success".into()),
    }
    let active = store.active_effect_ids();
    assert_eq!(active.len(), 1);
    match active.first() {
        Some(id) => assert_eq!(id.as_str(), "effect-1"),
        None => return Err("expected effect to remain active".into()),
    }

    let outcome = store.dispatch_effect_result(
        &EffectId::new("effect-1")?,
        LifecycleEvent::Set { value: 42 },
    )?;
    assert!(!outcome.ignored);
    assert_eq!(outcome.snapshot.state.value, 42);
    assert_eq!(outcome.snapshot.revision, 2);
    assert!(store.active_effect_ids().is_empty());
    Ok(())
}

#[test]
fn api_response_whose_parsed_event_fails_leaves_effect_active()
-> Result<(), Box<dyn std::error::Error>> {
    let store = Store::new(ApiReducer, ApiState::new());
    store.dispatch(ApiEvent::Start {
        effect_id: "req-1".to_owned(),
    })?;

    let body = serde_json::to_vec(&Payload { value: 13 })?;
    let result = store.dispatch_api_response(&response("req-1", body)?, &ValueParser);
    match result {
        Err(StoreError::Reducer(message)) => assert_eq!(message, "reducer failure"),
        Err(other) => return Err(format!("expected reducer error, got {other:?}").into()),
        Ok(_) => return Err("expected reducer error, got success".into()),
    }
    assert_eq!(store.active_effect_ids().len(), 1);

    let body = serde_json::to_vec(&Payload { value: 42 })?;
    let outcome = store.dispatch_api_response(&response("req-1", body)?, &ValueParser)?;
    assert!(!outcome.ignored);
    assert_eq!(outcome.snapshot.state.value, 42);
    assert!(store.active_effect_ids().is_empty());
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn observer_that_closes_screen_during_dispatch_omits_cancelled_effects_and_lists_cancellations()
-> Result<(), Box<dyn std::error::Error>> {
    let store = Arc::new(Store::new(LifecycleReducer, LifecycleState::new()));
    let closed = Arc::new(AtomicBool::new(false));
    let closed_clone = Arc::clone(&closed);
    let store_clone = Arc::clone(&store);
    store.add_observer(move |snapshot: &Snapshot<LifecycleState>| {
        if snapshot.revision == 1 && !closed_clone.load(Ordering::SeqCst) {
            closed_clone.store(true, Ordering::SeqCst);
            let _ = store_clone.close_screen();
        }
    });

    let outcome = store.dispatch(emit("effect-1"))?;
    assert!(outcome.snapshot.closed);
    assert!(outcome.effects.is_empty());
    assert_eq!(outcome.cancelled_effects.len(), 1);
    match outcome.cancelled_effects.first() {
        Some(cancelled) => assert_eq!(cancelled.effect_id.as_str(), "effect-1"),
        None => return Err("expected one cancelled effect".into()),
    }
    assert!(store.is_closed());
    assert!(store.active_effect_ids().is_empty());
    Ok(())
}

#[cfg(target_arch = "wasm32")]
#[test]
fn observer_that_closes_screen_during_dispatch_omits_cancelled_effects_and_lists_cancellations()
-> Result<(), Box<dyn std::error::Error>> {
    let store = Rc::new(Store::new(LifecycleReducer, LifecycleState::new()));
    let closed = Arc::new(AtomicBool::new(false));
    let closed_clone = Arc::clone(&closed);
    let store_clone = Rc::clone(&store);
    store.add_observer(move |snapshot: &Snapshot<LifecycleState>| {
        if snapshot.revision == 1 && !closed_clone.load(Ordering::SeqCst) {
            closed_clone.store(true, Ordering::SeqCst);
            let _ = store_clone.close_screen();
        }
    });

    let outcome = store.dispatch(emit("effect-1"))?;
    assert!(outcome.snapshot.closed);
    assert!(outcome.effects.is_empty());
    assert_eq!(outcome.cancelled_effects.len(), 1);
    match outcome.cancelled_effects.first() {
        Some(cancelled) => assert_eq!(cancelled.effect_id.as_str(), "effect-1"),
        None => return Err("expected one cancelled effect".into()),
    }
    assert!(store.is_closed());
    assert!(store.active_effect_ids().is_empty());
    Ok(())
}

#[test]
fn registering_effect_id_with_empty_public_value_fails_with_empty_effect_id_error()
-> Result<(), Box<dyn std::error::Error>> {
    let mut tracker = EffectTracker::new();
    let id = EffectId {
        value: String::new(),
    };
    match tracker.register(id) {
        Err(CoreError::EmptyEffectId) => Ok(()),
        Err(other) => Err(format!("expected EmptyEffectId, got {other:?}").into()),
        Ok(_) => Err("expected EmptyEffectId, got success".into()),
    }
}

#[test]
fn deserializing_effect_id_with_empty_or_whitespace_value_fails_and_valid_succeeds()
-> Result<(), Box<dyn std::error::Error>> {
    assert!(serde_json::from_str::<EffectId>(r#"{"value": ""}"#).is_err());
    assert!(serde_json::from_str::<EffectId>(r#"{"value": "   "}"#).is_err());
    let valid: EffectId = serde_json::from_str(r#"{"value": "effect-1"}"#)?;
    assert_eq!(valid.as_str(), "effect-1");
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn later_queued_failure_does_not_drop_following_queued_event()
-> Result<(), Box<dyn std::error::Error>> {
    let store = Arc::new(Store::new(LifecycleReducer, LifecycleState::new()));
    let dispatched = Arc::new(AtomicBool::new(false));
    let dispatched_clone = Arc::clone(&dispatched);
    let store_clone = Arc::clone(&store);
    store.add_observer(move |snapshot: &Snapshot<LifecycleState>| {
        if snapshot.revision == 1 && !dispatched_clone.load(Ordering::SeqCst) {
            dispatched_clone.store(true, Ordering::SeqCst);
            let _ = store_clone.dispatch(LifecycleEvent::Fail);
            let _ = store_clone.dispatch(LifecycleEvent::Set { value: 42 });
        }
    });

    let outcome = store.dispatch(emit("effect-1"))?;
    assert!(!outcome.ignored);
    assert_eq!(outcome.snapshot.revision, 2);
    assert_eq!(outcome.snapshot.state.value, 42);
    assert_eq!(outcome.effects.len(), 1);
    assert_eq!(outcome.later_errors.len(), 1);
    match outcome.later_errors.first() {
        Some(StoreError::Reducer(message)) => assert_eq!(message, "reducer failure"),
        Some(other) => {
            return Err(format!("expected reducer later error, got {other:?}").into());
        }
        None => return Err("expected one later error".into()),
    }
    assert_eq!(store.active_effect_ids().len(), 1);
    Ok(())
}

#[cfg(target_arch = "wasm32")]
#[test]
fn later_queued_failure_does_not_drop_following_queued_event()
-> Result<(), Box<dyn std::error::Error>> {
    let store = Rc::new(Store::new(LifecycleReducer, LifecycleState::new()));
    let dispatched = Arc::new(AtomicBool::new(false));
    let dispatched_clone = Arc::clone(&dispatched);
    let store_clone = Rc::clone(&store);
    store.add_observer(move |snapshot: &Snapshot<LifecycleState>| {
        if snapshot.revision == 1 && !dispatched_clone.load(Ordering::SeqCst) {
            dispatched_clone.store(true, Ordering::SeqCst);
            let _ = store_clone.dispatch(LifecycleEvent::Fail);
            let _ = store_clone.dispatch(LifecycleEvent::Set { value: 42 });
        }
    });

    let outcome = store.dispatch(emit("effect-1"))?;
    assert!(!outcome.ignored);
    assert_eq!(outcome.snapshot.revision, 2);
    assert_eq!(outcome.snapshot.state.value, 42);
    assert_eq!(outcome.effects.len(), 1);
    assert_eq!(outcome.later_errors.len(), 1);
    match outcome.later_errors.first() {
        Some(StoreError::Reducer(message)) => assert_eq!(message, "reducer failure"),
        Some(other) => {
            return Err(format!("expected reducer later error, got {other:?}").into());
        }
        None => return Err("expected one later error".into()),
    }
    assert_eq!(store.active_effect_ids().len(), 1);
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn first_observer_closing_screen_does_not_reorder_second_observer_snapshots()
-> Result<(), Box<dyn std::error::Error>> {
    let store = Arc::new(Store::new(LifecycleReducer, LifecycleState::new()));
    let closed = Arc::new(AtomicBool::new(false));
    let closed_clone = Arc::clone(&closed);
    let store_clone = Arc::clone(&store);
    store.add_observer(move |snapshot: &Snapshot<LifecycleState>| {
        if snapshot.revision == 1 && !closed_clone.load(Ordering::SeqCst) {
            closed_clone.store(true, Ordering::SeqCst);
            let _ = store_clone.close_screen();
        }
    });
    let seen: Arc<Mutex<Vec<Snapshot<LifecycleState>>>> = Arc::new(Mutex::new(Vec::new()));
    let seen_clone = Arc::clone(&seen);
    store.add_observer(move |snapshot: &Snapshot<LifecycleState>| {
        let mut guard = match seen_clone.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        };
        guard.push(snapshot.clone());
    });

    let outcome = store.dispatch(emit("effect-1"))?;
    assert!(outcome.snapshot.closed);
    let seen = match seen.lock() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    };
    assert_eq!(seen.len(), 2);
    let revisions: Vec<u32> = seen.iter().map(|snapshot| snapshot.revision).collect();
    assert_eq!(revisions, vec![1, 2]);
    assert!(revisions.windows(2).all(|window| window[1] > window[0]));
    match seen.last() {
        Some(snapshot) => assert!(snapshot.closed),
        None => return Err("expected closed snapshot".into()),
    }
    Ok(())
}

#[cfg(target_arch = "wasm32")]
#[test]
fn first_observer_closing_screen_does_not_reorder_second_observer_snapshots()
-> Result<(), Box<dyn std::error::Error>> {
    let store = Rc::new(Store::new(LifecycleReducer, LifecycleState::new()));
    let closed = Arc::new(AtomicBool::new(false));
    let closed_clone = Arc::clone(&closed);
    let store_clone = Rc::clone(&store);
    store.add_observer(move |snapshot: &Snapshot<LifecycleState>| {
        if snapshot.revision == 1 && !closed_clone.load(Ordering::SeqCst) {
            closed_clone.store(true, Ordering::SeqCst);
            let _ = store_clone.close_screen();
        }
    });
    let seen: Arc<Mutex<Vec<Snapshot<LifecycleState>>>> = Arc::new(Mutex::new(Vec::new()));
    let seen_clone = Arc::clone(&seen);
    store.add_observer(move |snapshot: &Snapshot<LifecycleState>| {
        let mut guard = match seen_clone.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        };
        guard.push(snapshot.clone());
    });

    let outcome = store.dispatch(emit("effect-1"))?;
    assert!(outcome.snapshot.closed);
    let seen = match seen.lock() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    };
    assert_eq!(seen.len(), 2);
    let revisions: Vec<u32> = seen.iter().map(|snapshot| snapshot.revision).collect();
    assert_eq!(revisions, vec![1, 2]);
    assert!(revisions.windows(2).all(|window| window[1] > window[0]));
    match seen.last() {
        Some(snapshot) => assert!(snapshot.closed),
        None => return Err("expected closed snapshot".into()),
    }
    Ok(())
}
