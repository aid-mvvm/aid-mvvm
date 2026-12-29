//! Integration tests for Store Send + Sync bounds on native targets.

#[cfg(not(target_arch = "wasm32"))]
use aid_mvvm_core::{EffectId, HasEffectId, Reducer, Snapshot, Store, Transition};
#[cfg(not(target_arch = "wasm32"))]
use std::sync::{Arc, Mutex};

#[cfg(not(target_arch = "wasm32"))]
#[derive(Debug, Clone, PartialEq, Eq)]
struct SendState {
    value: i32,
}

#[cfg(not(target_arch = "wasm32"))]
#[derive(Debug, Clone, PartialEq, Eq)]
enum SendEvent {
    Set { value: i32 },
}

#[cfg(not(target_arch = "wasm32"))]
#[derive(Debug, Clone, PartialEq, Eq)]
struct SendEffect {
    id: EffectId,
}

#[cfg(not(target_arch = "wasm32"))]
impl HasEffectId for SendEffect {
    fn effect_id(&self) -> &EffectId {
        &self.id
    }
}

#[cfg(not(target_arch = "wasm32"))]
#[derive(Debug, Clone, Default)]
struct SendReducer;

#[cfg(not(target_arch = "wasm32"))]
impl Reducer for SendReducer {
    type State = SendState;
    type Event = SendEvent;
    type Effect = SendEffect;
    type Error = String;

    fn reduce(
        &self,
        state: &Self::State,
        event: Self::Event,
    ) -> Result<Transition<Self::State, Self::Effect>, Self::Error> {
        match event {
            SendEvent::Set { value } => {
                let mut next = state.clone();
                next.value = value;
                Ok(Transition::state_only(next))
            }
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn store_with_send_components_is_send_and_sync() -> Result<(), Box<dyn std::error::Error>> {
    fn assert_send_sync<T: Send + Sync>() {}
    assert_send_sync::<Store<SendReducer>>();

    let store = Store::new(SendReducer, SendState { value: 0 });
    let seen: Arc<Mutex<Vec<Snapshot<SendState>>>> = Arc::new(Mutex::new(Vec::new()));
    let seen_clone = Arc::clone(&seen);
    store.add_observer(move |snapshot: &Snapshot<SendState>| {
        let mut guard = match seen_clone.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        };
        guard.push(snapshot.clone());
    });

    store.dispatch(SendEvent::Set { value: 1 })?;
    let seen = match seen.lock() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    };
    assert_eq!(seen.len(), 1);
    assert_eq!(seen[0].state.value, 1);
    Ok(())
}
