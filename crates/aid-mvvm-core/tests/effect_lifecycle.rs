//! Integration tests for effect identity, duplicate handling, effect
//! completion, stale results, and screen closure cancellation.

use aid_mvvm_core::{
    CoreError, EffectId, HasEffectId, Reducer, Snapshot, Store, StoreError, Transition,
};
use std::sync::{Arc, Mutex, MutexGuard};

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    match mutex.lock() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    }
}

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
    Emit { effect_ids: Vec<String> },
    Set { value: i32 },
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
            LifecycleEvent::Emit { effect_ids } => {
                let mut effects = Vec::new();
                for effect_id in effect_ids {
                    let id = EffectId::new(effect_id).map_err(|err| err.to_string())?;
                    effects.push(LifecycleEffect { id });
                }
                Ok(Transition::new(state.clone(), effects))
            }
            LifecycleEvent::Set { value } => {
                let mut next = state.clone();
                next.value = value;
                Ok(Transition::state_only(next))
            }
        }
    }
}

fn emit(ids: &[&str]) -> LifecycleEvent {
    LifecycleEvent::Emit {
        effect_ids: ids.iter().map(|id| (*id).to_owned()).collect(),
    }
}

fn active_id_strings(store: &Store<LifecycleReducer>) -> Vec<String> {
    store
        .active_effect_ids()
        .iter()
        .map(|id| id.as_str().to_owned())
        .collect()
}

#[test]
fn effect_id_new_rejects_empty_value_with_empty_effect_id_error()
-> Result<(), Box<dyn std::error::Error>> {
    match EffectId::new("") {
        Err(CoreError::EmptyEffectId) => Ok(()),
        Err(other) => Err(format!("expected EmptyEffectId, got {other:?}").into()),
        Ok(_) => Err("expected EmptyEffectId, got success".into()),
    }
}

#[test]
fn effect_id_new_rejects_whitespace_only_value_with_empty_effect_id_error()
-> Result<(), Box<dyn std::error::Error>> {
    match EffectId::new("   \t\n ") {
        Err(CoreError::EmptyEffectId) => Ok(()),
        Err(other) => Err(format!("expected EmptyEffectId, got {other:?}").into()),
        Ok(_) => Err("expected EmptyEffectId, got success".into()),
    }
}

#[test]
fn duplicate_active_effect_id_fails_and_rolls_back_earlier_ids_without_mutating_state()
-> Result<(), Box<dyn std::error::Error>> {
    let store = Store::new(LifecycleReducer, LifecycleState::new());
    store.dispatch(emit(&["a", "b"]))?;
    let before = store.snapshot();

    let result = store.dispatch(emit(&["c", "a"]));
    match result {
        Err(StoreError::Core(CoreError::DuplicateEffectId { effect_id })) => {
            assert_eq!(effect_id, "a");
        }
        Err(other) => {
            return Err(format!("expected duplicate effect id error, got {other:?}").into());
        }
        Ok(_) => return Err("expected duplicate effect id error, got success".into()),
    }

    assert_eq!(store.snapshot(), before);
    assert_eq!(
        active_id_strings(&store),
        vec!["a".to_owned(), "b".to_owned()]
    );
    Ok(())
}

#[test]
fn dispatch_effect_result_completes_active_effect_and_applies_event()
-> Result<(), Box<dyn std::error::Error>> {
    let store = Store::new(LifecycleReducer, LifecycleState::new());
    store.dispatch(emit(&["effect-1"]))?;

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
fn dispatch_effect_result_ignores_duplicate_effect_id_without_notifying()
-> Result<(), Box<dyn std::error::Error>> {
    let store = Store::new(LifecycleReducer, LifecycleState::new());
    let seen: Arc<Mutex<Vec<Snapshot<LifecycleState>>>> = Arc::new(Mutex::new(Vec::new()));
    let seen_clone = Arc::clone(&seen);
    store.add_observer(move |snapshot: &Snapshot<LifecycleState>| {
        let mut guard = lock(&seen_clone);
        guard.push(snapshot.clone());
    });

    store.dispatch(emit(&["effect-1"]))?;
    store.dispatch_effect_result(
        &EffectId::new("effect-1")?,
        LifecycleEvent::Set { value: 7 },
    )?;
    let before = store.snapshot();
    let seen_before = lock(&seen).len();

    let outcome = store.dispatch_effect_result(
        &EffectId::new("effect-1")?,
        LifecycleEvent::Set { value: 99 },
    )?;
    assert!(outcome.ignored);
    assert_eq!(outcome.snapshot, before);
    assert_eq!(store.snapshot(), before);
    assert_eq!(lock(&seen).len(), seen_before);
    Ok(())
}

#[test]
fn dispatch_effect_result_ignores_unknown_effect_id_without_mutating_state()
-> Result<(), Box<dyn std::error::Error>> {
    let store = Store::new(LifecycleReducer, LifecycleState::new());
    store.dispatch(LifecycleEvent::Set { value: 3 })?;
    let before = store.snapshot();

    let outcome = store.dispatch_effect_result(
        &EffectId::new("unknown")?,
        LifecycleEvent::Set { value: 99 },
    )?;
    assert!(outcome.ignored);
    assert_eq!(outcome.snapshot, before);
    assert_eq!(store.snapshot(), before);
    Ok(())
}

#[test]
fn close_screen_cancels_all_active_effects_in_deterministic_order_and_notifies_closed()
-> Result<(), Box<dyn std::error::Error>> {
    let store = Store::new(LifecycleReducer, LifecycleState::new());
    let seen: Arc<Mutex<Vec<Snapshot<LifecycleState>>>> = Arc::new(Mutex::new(Vec::new()));
    let seen_clone = Arc::clone(&seen);
    store.add_observer(move |snapshot: &Snapshot<LifecycleState>| {
        let mut guard = lock(&seen_clone);
        guard.push(snapshot.clone());
    });

    store.dispatch(emit(&["b", "a", "c"]))?;
    let outcome = store.close_screen();

    assert!(!outcome.ignored);
    assert!(outcome.snapshot.closed);
    assert!(store.is_closed());
    assert!(store.active_effect_ids().is_empty());
    let cancelled_ids: Vec<&str> = outcome
        .cancelled_effects
        .iter()
        .map(|cancelled| cancelled.effect_id.as_str())
        .collect();
    assert_eq!(cancelled_ids, vec!["a", "b", "c"]);

    let seen = lock(&seen);
    assert_eq!(seen.len(), 2);
    match seen.last() {
        Some(snapshot) => assert!(snapshot.closed),
        None => return Err("expected closed snapshot notification".into()),
    }
    Ok(())
}

#[test]
fn close_screen_ignores_subsequent_stale_effect_results() -> Result<(), Box<dyn std::error::Error>>
{
    let store = Store::new(LifecycleReducer, LifecycleState::new());
    store.dispatch(emit(&["effect-1"]))?;
    store.close_screen();
    let before = store.snapshot();

    let outcome = store.dispatch_effect_result(
        &EffectId::new("effect-1")?,
        LifecycleEvent::Set { value: 99 },
    )?;
    assert!(outcome.ignored);
    assert_eq!(outcome.snapshot, before);
    assert_eq!(store.snapshot(), before);
    Ok(())
}

#[test]
fn close_screen_rejects_subsequent_dispatch_with_screen_closed()
-> Result<(), Box<dyn std::error::Error>> {
    let store = Store::new(LifecycleReducer, LifecycleState::new());
    store.close_screen();

    match store.dispatch(LifecycleEvent::Set { value: 1 }) {
        Err(StoreError::Core(CoreError::ScreenClosed)) => Ok(()),
        Err(other) => Err(format!("expected ScreenClosed, got {other:?}").into()),
        Ok(_) => Err("expected ScreenClosed, got success".into()),
    }
}

#[test]
fn close_screen_is_idempotent_on_second_call() -> Result<(), Box<dyn std::error::Error>> {
    let store = Store::new(LifecycleReducer, LifecycleState::new());
    store.dispatch(emit(&["effect-1"]))?;

    let first = store.close_screen();
    assert!(!first.ignored);
    assert_eq!(first.cancelled_effects.len(), 1);
    let revision_after_first = first.snapshot.revision;

    let second = store.close_screen();
    assert!(second.ignored);
    assert!(second.cancelled_effects.is_empty());
    assert!(second.effects.is_empty());
    assert_eq!(second.snapshot.revision, revision_after_first);
    assert!(second.snapshot.closed);
    Ok(())
}
