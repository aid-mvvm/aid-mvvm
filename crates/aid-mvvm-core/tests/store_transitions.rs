//! Integration tests for store state transitions, effect emission,
//! observer notification, reentrant dispatch ordering, and reducer errors.

use aid_mvvm_core::{
    CoreError, EffectId, HasEffectId, Reducer, Snapshot, Store, StoreError, Transition,
};
#[cfg(target_arch = "wasm32")]
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    match mutex.lock() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct CounterState {
    count: i32,
    last_timestamp: Option<u64>,
    last_request_id: Option<String>,
    last_payload: Option<String>,
}

impl CounterState {
    fn new() -> Self {
        Self {
            count: 0,
            last_timestamp: None,
            last_request_id: None,
            last_payload: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum CounterEvent {
    Increment { timestamp: u64, request_id: String },
    EmitEffect { effect_id: String },
    Fail,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct TestEffect {
    id: EffectId,
}

impl HasEffectId for TestEffect {
    fn effect_id(&self) -> &EffectId {
        &self.id
    }
}

#[derive(Debug, Clone, Default)]
struct CounterReducer;

impl Reducer for CounterReducer {
    type State = CounterState;
    type Event = CounterEvent;
    type Effect = TestEffect;
    type Error = String;

    fn reduce(
        &self,
        state: &Self::State,
        event: Self::Event,
    ) -> Result<Transition<Self::State, Self::Effect>, Self::Error> {
        match event {
            CounterEvent::Increment {
                timestamp,
                request_id,
            } => {
                let mut next = state.clone();
                next.count += 1;
                next.last_timestamp = Some(timestamp);
                next.last_request_id = Some(request_id);
                Ok(Transition::state_only(next))
            }
            CounterEvent::EmitEffect { effect_id } => {
                let id = EffectId::new(effect_id).map_err(|err| err.to_string())?;
                Ok(Transition::new(state.clone(), vec![TestEffect { id }]))
            }
            CounterEvent::Fail => Err("reducer failure".to_owned()),
        }
    }
}

fn increment(timestamp: u64, request_id: &str) -> CounterEvent {
    CounterEvent::Increment {
        timestamp,
        request_id: request_id.to_owned(),
    }
}

#[test]
fn dispatch_updates_state_and_increments_revision_deterministically_with_event_data()
-> Result<(), Box<dyn std::error::Error>> {
    let store = Store::new(CounterReducer, CounterState::new());

    let first = store.dispatch(increment(1_700_000_000, "req-1"))?;
    assert_eq!(first.snapshot.revision, 1);
    assert_eq!(first.snapshot.state.count, 1);
    assert_eq!(first.snapshot.state.last_timestamp, Some(1_700_000_000));
    assert_eq!(
        first.snapshot.state.last_request_id.as_deref(),
        Some("req-1")
    );
    assert!(!first.ignored);
    assert!(first.effects.is_empty());

    let second = store.dispatch(increment(1_700_000_001, "req-2"))?;
    assert_eq!(second.snapshot.revision, 2);
    assert_eq!(second.snapshot.state.count, 2);
    assert_eq!(second.snapshot.state.last_timestamp, Some(1_700_000_001));
    assert_eq!(
        second.snapshot.state.last_request_id.as_deref(),
        Some("req-2")
    );

    let snapshot = store.snapshot();
    assert_eq!(snapshot.revision, 2);
    assert_eq!(snapshot.state.count, 2);
    Ok(())
}

#[test]
fn dispatch_returns_emitted_effects_and_registers_their_ids()
-> Result<(), Box<dyn std::error::Error>> {
    let store = Store::new(CounterReducer, CounterState::new());

    let outcome = store.dispatch(CounterEvent::EmitEffect {
        effect_id: "effect-1".to_owned(),
    })?;
    assert_eq!(outcome.effects.len(), 1);
    match outcome.effects.first() {
        Some(effect) => assert_eq!(effect.effect_id().as_str(), "effect-1"),
        None => return Err("expected one emitted effect".into()),
    }
    assert_eq!(outcome.snapshot.revision, 1);

    let active = store.active_effect_ids();
    assert_eq!(active.len(), 1);
    match active.first() {
        Some(id) => assert_eq!(id.as_str(), "effect-1"),
        None => return Err("expected one active effect id".into()),
    }
    Ok(())
}

#[test]
fn observer_receives_every_transition_snapshot_in_order() -> Result<(), Box<dyn std::error::Error>>
{
    let store = Store::new(CounterReducer, CounterState::new());
    let seen: Arc<Mutex<Vec<Snapshot<CounterState>>>> = Arc::new(Mutex::new(Vec::new()));
    let seen_clone = Arc::clone(&seen);
    store.add_observer(move |snapshot: &Snapshot<CounterState>| {
        let mut guard = lock(&seen_clone);
        guard.push(snapshot.clone());
    });

    store.dispatch(increment(10, "req-1"))?;
    store.dispatch(increment(11, "req-2"))?;
    store.dispatch(increment(12, "req-3"))?;

    let seen = lock(&seen);
    assert_eq!(seen.len(), 3);
    let revisions: Vec<u32> = seen.iter().map(|snapshot| snapshot.revision).collect();
    assert_eq!(revisions, vec![1, 2, 3]);
    let counts: Vec<i32> = seen.iter().map(|snapshot| snapshot.state.count).collect();
    assert_eq!(counts, vec![1, 2, 3]);
    Ok(())
}

#[test]
fn remove_observer_stops_further_notifications() -> Result<(), Box<dyn std::error::Error>> {
    let store = Store::new(CounterReducer, CounterState::new());
    let seen: Arc<Mutex<Vec<Snapshot<CounterState>>>> = Arc::new(Mutex::new(Vec::new()));
    let seen_clone = Arc::clone(&seen);
    let observer_id = store.add_observer(move |snapshot: &Snapshot<CounterState>| {
        let mut guard = lock(&seen_clone);
        guard.push(snapshot.clone());
    });

    store.dispatch(increment(10, "req-1"))?;
    assert!(store.remove_observer(observer_id));
    assert!(!store.remove_observer(observer_id));

    store.dispatch(increment(11, "req-2"))?;

    let seen = lock(&seen);
    assert_eq!(seen.len(), 1);
    match seen.first() {
        Some(snapshot) => assert_eq!(snapshot.revision, 1),
        None => return Err("expected one observed snapshot".into()),
    }
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn reentrant_observer_dispatch_is_serialized_in_revision_order()
-> Result<(), Box<dyn std::error::Error>> {
    let store = Arc::new(Store::new(CounterReducer, CounterState::new()));
    let seen: Arc<Mutex<Vec<Snapshot<CounterState>>>> = Arc::new(Mutex::new(Vec::new()));
    let seen_clone = Arc::clone(&seen);
    let dispatched = Arc::new(AtomicBool::new(false));
    let dispatched_clone = Arc::clone(&dispatched);
    let store_clone = Arc::clone(&store);

    store.add_observer(move |snapshot: &Snapshot<CounterState>| {
        {
            let mut guard = lock(&seen_clone);
            guard.push(snapshot.clone());
        }
        if snapshot.revision == 1 && !dispatched_clone.load(Ordering::SeqCst) {
            dispatched_clone.store(true, Ordering::SeqCst);
            let _ = store_clone.dispatch(increment(99, "follow-up"));
        }
    });

    let outcome = store.dispatch(increment(10, "initial"))?;
    assert_eq!(outcome.snapshot.revision, 2);
    assert_eq!(outcome.snapshot.state.count, 2);
    assert_eq!(
        outcome.snapshot.state.last_request_id.as_deref(),
        Some("follow-up")
    );
    assert!(dispatched.load(Ordering::SeqCst));

    let seen = lock(&seen);
    assert_eq!(seen.len(), 2);
    let revisions: Vec<u32> = seen.iter().map(|snapshot| snapshot.revision).collect();
    assert_eq!(revisions, vec![1, 2]);
    let counts: Vec<i32> = seen.iter().map(|snapshot| snapshot.state.count).collect();
    assert_eq!(counts, vec![1, 2]);
    Ok(())
}

#[cfg(target_arch = "wasm32")]
#[test]
fn reentrant_observer_dispatch_is_serialized_in_revision_order()
-> Result<(), Box<dyn std::error::Error>> {
    let store = Rc::new(Store::new(CounterReducer, CounterState::new()));
    let seen: Arc<Mutex<Vec<Snapshot<CounterState>>>> = Arc::new(Mutex::new(Vec::new()));
    let seen_clone = Arc::clone(&seen);
    let dispatched = Arc::new(AtomicBool::new(false));
    let dispatched_clone = Arc::clone(&dispatched);
    let store_clone = Rc::clone(&store);

    store.add_observer(move |snapshot: &Snapshot<CounterState>| {
        {
            let mut guard = lock(&seen_clone);
            guard.push(snapshot.clone());
        }
        if snapshot.revision == 1 && !dispatched_clone.load(Ordering::SeqCst) {
            dispatched_clone.store(true, Ordering::SeqCst);
            let _ = store_clone.dispatch(increment(99, "follow-up"));
        }
    });

    let outcome = store.dispatch(increment(10, "initial"))?;
    assert_eq!(outcome.snapshot.revision, 2);
    assert_eq!(outcome.snapshot.state.count, 2);
    assert_eq!(
        outcome.snapshot.state.last_request_id.as_deref(),
        Some("follow-up")
    );
    assert!(dispatched.load(Ordering::SeqCst));

    let seen = lock(&seen);
    assert_eq!(seen.len(), 2);
    let revisions: Vec<u32> = seen.iter().map(|snapshot| snapshot.revision).collect();
    assert_eq!(revisions, vec![1, 2]);
    let counts: Vec<i32> = seen.iter().map(|snapshot| snapshot.state.count).collect();
    assert_eq!(counts, vec![1, 2]);
    Ok(())
}

#[test]
fn reducer_error_returns_typed_error_without_mutating_state_or_notifying()
-> Result<(), Box<dyn std::error::Error>> {
    let store = Store::new(CounterReducer, CounterState::new());
    let seen: Arc<Mutex<Vec<Snapshot<CounterState>>>> = Arc::new(Mutex::new(Vec::new()));
    let seen_clone = Arc::clone(&seen);
    store.add_observer(move |snapshot: &Snapshot<CounterState>| {
        let mut guard = lock(&seen_clone);
        guard.push(snapshot.clone());
    });

    store.dispatch(increment(10, "req-1"))?;
    let before = store.snapshot();

    let result = store.dispatch(CounterEvent::Fail);
    match result {
        Err(StoreError::Reducer(message)) => assert_eq!(message, "reducer failure"),
        Err(other) => return Err(format!("expected reducer error, got {other:?}").into()),
        Ok(_) => return Err("expected reducer error, got success".into()),
    }

    let after = store.snapshot();
    assert_eq!(after, before);
    assert_eq!(after.revision, 1);
    assert_eq!(after.state.count, 1);
    assert_eq!(lock(&seen).len(), 1);
    let _ = CoreError::ScreenClosed;
    Ok(())
}
