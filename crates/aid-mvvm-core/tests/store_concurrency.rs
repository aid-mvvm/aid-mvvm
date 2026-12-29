//! Native concurrency tests for store dispatch races.

#[cfg(not(target_arch = "wasm32"))]
use aid_mvvm_core::{EffectId, HasEffectId, Reducer, Store, Transition};
#[cfg(not(target_arch = "wasm32"))]
use std::sync::Arc;
#[cfg(not(target_arch = "wasm32"))]
use std::thread;

#[cfg(not(target_arch = "wasm32"))]
#[derive(Debug, Clone, PartialEq, Eq)]
struct ConcurrencyState {
    value: i32,
    count: i32,
}

#[cfg(not(target_arch = "wasm32"))]
impl ConcurrencyState {
    fn new() -> Self {
        Self { value: 0, count: 0 }
    }
}

#[cfg(not(target_arch = "wasm32"))]
#[derive(Debug, Clone, PartialEq, Eq)]
enum ConcurrencyEvent {
    Emit { effect_id: String },
    Set { value: i32 },
    Increment,
}

#[cfg(not(target_arch = "wasm32"))]
#[derive(Debug, Clone, PartialEq, Eq)]
struct ConcurrencyEffect {
    id: EffectId,
}

#[cfg(not(target_arch = "wasm32"))]
impl HasEffectId for ConcurrencyEffect {
    fn effect_id(&self) -> &EffectId {
        &self.id
    }
}

#[cfg(not(target_arch = "wasm32"))]
#[derive(Debug, Clone, Default)]
struct ConcurrencyReducer;

#[cfg(not(target_arch = "wasm32"))]
impl Reducer for ConcurrencyReducer {
    type State = ConcurrencyState;
    type Event = ConcurrencyEvent;
    type Effect = ConcurrencyEffect;
    type Error = String;

    fn reduce(
        &self,
        state: &Self::State,
        event: Self::Event,
    ) -> Result<Transition<Self::State, Self::Effect>, Self::Error> {
        match event {
            ConcurrencyEvent::Emit { effect_id } => {
                let id = EffectId::new(effect_id).map_err(|err| err.to_string())?;
                Ok(Transition::new(
                    state.clone(),
                    vec![ConcurrencyEffect { id }],
                ))
            }
            ConcurrencyEvent::Set { value } => {
                let mut next = state.clone();
                next.value = value;
                Ok(Transition::state_only(next))
            }
            ConcurrencyEvent::Increment => {
                let mut next = state.clone();
                next.count += 1;
                Ok(Transition::state_only(next))
            }
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn concurrent_effect_results_for_same_effect_apply_only_once()
-> Result<(), Box<dyn std::error::Error>> {
    let store = Arc::new(Store::new(ConcurrencyReducer, ConcurrencyState::new()));
    store.dispatch(ConcurrencyEvent::Emit {
        effect_id: "effect-1".to_owned(),
    })?;
    let effect_id = EffectId::new("effect-1")?;
    let first_store = Arc::clone(&store);
    let first_id = effect_id.clone();
    let first = thread::spawn(move || {
        let _ = first_store.dispatch_effect_result(&first_id, ConcurrencyEvent::Set { value: 10 });
    });
    let second_store = Arc::clone(&store);
    let second = thread::spawn(move || {
        let _ =
            second_store.dispatch_effect_result(&effect_id, ConcurrencyEvent::Set { value: 20 });
    });
    match first.join() {
        Ok(()) => {}
        Err(_) => return Err("first concurrent thread failed to join".into()),
    }
    match second.join() {
        Ok(()) => {}
        Err(_) => return Err("second concurrent thread failed to join".into()),
    }
    let snapshot = store.snapshot();
    assert_eq!(snapshot.revision, 2);
    assert!(snapshot.state.value == 10 || snapshot.state.value == 20);
    assert!(store.active_effect_ids().is_empty());
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn concurrent_dispatches_do_not_strand_queued_events() -> Result<(), Box<dyn std::error::Error>> {
    let store = Arc::new(Store::new(ConcurrencyReducer, ConcurrencyState::new()));
    let mut handles = Vec::new();
    for _ in 0..8 {
        let store_clone = Arc::clone(&store);
        handles.push(thread::spawn(move || {
            for _ in 0..25 {
                let _ = store_clone.dispatch(ConcurrencyEvent::Increment);
            }
        }));
    }
    for handle in handles {
        match handle.join() {
            Ok(()) => {}
            Err(_) => return Err("concurrent dispatch thread failed to join".into()),
        }
    }
    let snapshot = store.snapshot();
    assert_eq!(snapshot.state.count, 200);
    assert_eq!(snapshot.revision, 200);
    Ok(())
}
