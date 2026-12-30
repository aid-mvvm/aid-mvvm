//! Queued flag on dispatch outcomes for immediate, re-entrant, cross-thread,
//! and ignored calls.

use aid_mvvm_core::{
    ApiResponse, EffectId, HasEffectId, Reducer, ResponseParser, Snapshot, Store, Transition,
};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread;

#[derive(Debug, Clone, PartialEq, Eq)]
struct QueueState {
    count: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum QueueEvent {
    Increment,
    Emit { effect_id: String },
    Set { value: i32 },
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct QueueEffect {
    id: EffectId,
}

impl HasEffectId for QueueEffect {
    fn effect_id(&self) -> &EffectId {
        &self.id
    }
}

#[derive(Debug, Clone, Default)]
struct QueueReducer;

impl Reducer for QueueReducer {
    type State = QueueState;
    type Event = QueueEvent;
    type Effect = QueueEffect;
    type Error = String;

    fn reduce(
        &self,
        state: &Self::State,
        event: Self::Event,
    ) -> Result<Transition<Self::State, Self::Effect>, Self::Error> {
        match event {
            QueueEvent::Increment => {
                let mut next = state.clone();
                next.count += 1;
                Ok(Transition::state_only(next))
            }
            QueueEvent::Emit { effect_id } => {
                let id = EffectId::new(effect_id).map_err(|err| err.to_string())?;
                Ok(Transition::new(state.clone(), vec![QueueEffect { id }]))
            }
            QueueEvent::Set { value } => {
                let mut next = state.clone();
                next.count = value;
                Ok(Transition::state_only(next))
            }
        }
    }
}

impl ResponseParser<QueueEvent> for QueueReducer {
    fn parse_response(
        &self,
        _response: &ApiResponse,
    ) -> Result<QueueEvent, aid_mvvm_core::CoreError> {
        Ok(QueueEvent::Set { value: 7 })
    }
}

fn store() -> Store<QueueReducer> {
    Store::new(QueueReducer, QueueState { count: 0 })
}

struct BlockingObserver {
    entered: Mutex<Option<Sender<()>>>,
    release: Mutex<Option<Receiver<()>>>,
    fired: AtomicBool,
}

impl aid_mvvm_core::Observer<QueueState> for BlockingObserver {
    fn on_snapshot(&self, _snapshot: &Snapshot<QueueState>) {
        if self.fired.swap(true, Ordering::SeqCst) {
            return;
        }
        if let Some(tx) = self.entered.lock().ok().and_then(|mut guard| guard.take()) {
            let _ = tx.send(());
        }
        if let Some(rx) = self.release.lock().ok().and_then(|mut guard| guard.take()) {
            let _ = rx.recv();
        }
    }
}

#[test]
fn immediate_dispatch_without_effects_is_not_queued() -> Result<(), Box<dyn std::error::Error>> {
    let store = store();
    let outcome = store.dispatch(QueueEvent::Increment)?;
    assert!(!outcome.queued);
    assert!(!outcome.ignored);
    assert!(outcome.effects.is_empty());
    assert_eq!(outcome.snapshot.state.count, 1);
    Ok(())
}

struct ReentrantObserver {
    store: Arc<Store<QueueReducer>>,
    fired: AtomicBool,
    nested: Arc<Mutex<Option<aid_mvvm_core::DispatchOutcome<QueueState, QueueEffect, String>>>>,
}

impl aid_mvvm_core::Observer<QueueState> for ReentrantObserver {
    fn on_snapshot(&self, _snapshot: &Snapshot<QueueState>) {
        if self.fired.swap(true, Ordering::SeqCst) {
            return;
        }
        if let Ok(outcome) = self.store.dispatch(QueueEvent::Increment)
            && let Ok(mut guard) = self.nested.lock()
        {
            *guard = Some(outcome);
        }
    }
}

#[test]
fn reentrant_observer_dispatch_is_queued_and_outer_dispatch_is_not()
-> Result<(), Box<dyn std::error::Error>> {
    let store = Arc::new(store());
    let nested = Arc::new(Mutex::new(None));
    store.add_observer(ReentrantObserver {
        store: Arc::clone(&store),
        fired: AtomicBool::new(false),
        nested: Arc::clone(&nested),
    });
    let outer = store.dispatch(QueueEvent::Increment)?;
    assert!(!outer.queued);
    let nested_outcome = nested.lock().ok().and_then(|guard| guard.clone());
    let Some(nested_outcome) = nested_outcome else {
        return Err("nested dispatch did not run".into());
    };
    assert!(nested_outcome.queued);
    assert!(!nested_outcome.ignored);
    assert!(nested_outcome.effects.is_empty());
    assert_eq!(outer.snapshot.state.count, 2);
    Ok(())
}

type OwnerHandle = thread::JoinHandle<
    Result<
        aid_mvvm_core::DispatchOutcome<QueueState, QueueEffect, String>,
        aid_mvvm_core::StoreError<String>,
    >,
>;

#[cfg(not(target_arch = "wasm32"))]
fn block_owner(
    store: &Arc<Store<QueueReducer>>,
) -> Result<(Sender<()>, OwnerHandle), Box<dyn std::error::Error>> {
    let (entered_tx, entered_rx) = mpsc::channel();
    let (release_tx, release_rx) = mpsc::channel();
    store.add_observer(BlockingObserver {
        entered: Mutex::new(Some(entered_tx)),
        release: Mutex::new(Some(release_rx)),
        fired: AtomicBool::new(false),
    });
    let owner = Arc::clone(store);
    let handle = thread::spawn(move || owner.dispatch(QueueEvent::Increment));
    entered_rx.recv()?;
    Ok((release_tx, handle))
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn cross_thread_dispatch_while_active_is_queued() -> Result<(), Box<dyn std::error::Error>> {
    let store = Arc::new(store());
    let (release_tx, owner) = block_owner(&store)?;
    let other = Arc::clone(&store);
    let queued = thread::spawn(move || other.dispatch(QueueEvent::Increment))
        .join()
        .map_err(|_| "queued thread panicked")??;
    assert!(queued.queued);
    assert!(!queued.ignored);
    assert!(queued.effects.is_empty());
    let _ = release_tx.send(());
    let outer = owner.join().map_err(|_| "owner thread panicked")??;
    assert!(!outer.queued);
    assert_eq!(store.snapshot().state.count, 2);
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn cross_thread_effect_result_while_active_is_queued() -> Result<(), Box<dyn std::error::Error>> {
    let store = Arc::new(store());
    store.dispatch(QueueEvent::Emit {
        effect_id: "effect-1".to_owned(),
    })?;
    let effect_id = EffectId::new("effect-1")?;
    let (release_tx, owner) = block_owner(&store)?;
    let other = Arc::clone(&store);
    let queued_id = effect_id.clone();
    let queued = thread::spawn(move || {
        other.dispatch_effect_result(&queued_id, QueueEvent::Set { value: 4 })
    })
    .join()
    .map_err(|_| "queued thread panicked")??;
    assert!(queued.queued);
    assert!(!queued.ignored);
    assert!(queued.effects.is_empty());
    let _ = release_tx.send(());
    let outer = owner.join().map_err(|_| "owner thread panicked")??;
    assert!(!outer.queued);
    assert_eq!(store.snapshot().state.count, 4);
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn cross_thread_api_response_while_active_is_queued() -> Result<(), Box<dyn std::error::Error>> {
    let store = Arc::new(store());
    store.dispatch(QueueEvent::Emit {
        effect_id: "effect-1".to_owned(),
    })?;
    let effect_id = EffectId::new("effect-1")?;
    let (release_tx, owner) = block_owner(&store)?;
    let other = Arc::clone(&store);
    let response = ApiResponse {
        effect_id,
        status: 200,
        headers: Vec::new(),
        body: Vec::new(),
    };
    let queued = thread::spawn(move || other.dispatch_api_response(&response, &QueueReducer))
        .join()
        .map_err(|_| "queued thread panicked")??;
    assert!(queued.queued);
    assert!(!queued.ignored);
    assert!(queued.effects.is_empty());
    let _ = release_tx.send(());
    let outer = owner.join().map_err(|_| "owner thread panicked")??;
    assert!(!outer.queued);
    assert_eq!(store.snapshot().state.count, 7);
    Ok(())
}

#[test]
fn stale_effect_result_and_api_response_are_ignored_and_not_queued()
-> Result<(), Box<dyn std::error::Error>> {
    let store = store();
    let unknown = EffectId::new("missing")?;
    let effect = store.dispatch_effect_result(&unknown, QueueEvent::Increment)?;
    assert!(effect.ignored);
    assert!(!effect.queued);
    let response = ApiResponse {
        effect_id: unknown,
        status: 200,
        headers: Vec::new(),
        body: Vec::new(),
    };
    let api = store.dispatch_api_response(&response, &QueueReducer)?;
    assert!(api.ignored);
    assert!(!api.queued);
    Ok(())
}

struct DuplicateObserver {
    store: Arc<Store<QueueReducer>>,
    effect_id: EffectId,
    fired: AtomicBool,
    nested: Arc<Mutex<Option<aid_mvvm_core::DispatchOutcome<QueueState, QueueEffect, String>>>>,
}

impl aid_mvvm_core::Observer<QueueState> for DuplicateObserver {
    fn on_snapshot(&self, _snapshot: &Snapshot<QueueState>) {
        if self.fired.swap(true, Ordering::SeqCst) {
            return;
        }
        if let Ok(outcome) = self
            .store
            .dispatch_effect_result(&self.effect_id, QueueEvent::Set { value: 9 })
            && let Ok(mut guard) = self.nested.lock()
        {
            *guard = Some(outcome);
        }
    }
}

#[test]
fn duplicate_effect_result_while_dispatch_is_active_is_ignored_and_not_queued()
-> Result<(), Box<dyn std::error::Error>> {
    let store = Arc::new(store());
    store.dispatch(QueueEvent::Emit {
        effect_id: "effect-1".to_owned(),
    })?;
    let effect_id = EffectId::new("effect-1")?;
    let nested = Arc::new(Mutex::new(None));
    store.add_observer(DuplicateObserver {
        store: Arc::clone(&store),
        effect_id: effect_id.clone(),
        fired: AtomicBool::new(false),
        nested: Arc::clone(&nested),
    });
    let outer = store.dispatch_effect_result(&effect_id, QueueEvent::Set { value: 3 })?;
    assert!(!outer.queued);
    let nested_outcome = nested.lock().ok().and_then(|guard| guard.clone());
    let Some(nested_outcome) = nested_outcome else {
        return Err("nested effect result did not run".into());
    };
    assert!(nested_outcome.ignored);
    assert!(!nested_outcome.queued);
    assert_eq!(store.snapshot().state.count, 3);
    Ok(())
}
