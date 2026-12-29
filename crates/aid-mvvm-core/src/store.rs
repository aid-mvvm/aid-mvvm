use crate::api::{ApiResponse, ResponseParser};
use crate::effect::{CancelEffect, EffectId, EffectTracker, HasEffectId};
use crate::error::{CoreError, StoreError};
use crate::reducer::Reducer;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

#[cfg(target_arch = "wasm32")]
use std::cell::{RefCell, RefMut};
#[cfg(target_arch = "wasm32")]
use std::rc::Rc;
#[cfg(not(target_arch = "wasm32"))]
use std::sync::{Arc, Mutex, MutexGuard};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ObserverId {
    pub value: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Snapshot<State> {
    pub revision: u32,
    pub state: State,
    pub closed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DispatchOutcome<State, Effect> {
    pub snapshot: Snapshot<State>,
    pub effects: Vec<Effect>,
    pub cancelled_effects: Vec<CancelEffect>,
    pub ignored: bool,
}

pub type DispatchResult<R> = Result<
    DispatchOutcome<<R as Reducer>::State, <R as Reducer>::Effect>,
    StoreError<<R as Reducer>::Error>,
>;

type TransitionStep<R> = Result<
    (Snapshot<<R as Reducer>::State>, Vec<<R as Reducer>::Effect>),
    StoreError<<R as Reducer>::Error>,
>;

#[cfg(not(target_arch = "wasm32"))]
pub trait Observer<State>: Send + Sync {
    fn on_snapshot(&self, snapshot: &Snapshot<State>);
}

#[cfg(target_arch = "wasm32")]
pub trait Observer<State> {
    fn on_snapshot(&self, snapshot: &Snapshot<State>);
}

#[cfg(not(target_arch = "wasm32"))]
impl<S, F> Observer<S> for F
where
    F: Fn(&Snapshot<S>) + Send + Sync,
{
    fn on_snapshot(&self, snapshot: &Snapshot<S>) {
        self(snapshot);
    }
}

#[cfg(target_arch = "wasm32")]
impl<S, F> Observer<S> for F
where
    F: Fn(&Snapshot<S>),
{
    fn on_snapshot(&self, snapshot: &Snapshot<S>) {
        self(snapshot);
    }
}

#[cfg(not(target_arch = "wasm32"))]
type ObserverPtr<State> = Arc<dyn Observer<State> + Send + Sync>;
#[cfg(target_arch = "wasm32")]
type ObserverPtr<State> = Rc<dyn Observer<State>>;

#[cfg(not(target_arch = "wasm32"))]
type InnerLock<R> = Mutex<Inner<R>>;
#[cfg(target_arch = "wasm32")]
type InnerLock<R> = RefCell<Inner<R>>;

#[cfg(not(target_arch = "wasm32"))]
type InnerGuard<'a, R> = MutexGuard<'a, Inner<R>>;
#[cfg(target_arch = "wasm32")]
type InnerGuard<'a, R> = RefMut<'a, Inner<R>>;

struct QueuedEvent<R: Reducer> {
    event: R::Event,
    result_effect_id: Option<EffectId>,
}

struct Inner<R: Reducer> {
    reducer: R,
    snapshot: Snapshot<R::State>,
    tracker: EffectTracker,
    observers: BTreeMap<ObserverId, ObserverPtr<R::State>>,
    next_observer_id: u32,
    queue: VecDeque<QueuedEvent<R>>,
    dispatching: bool,
    pending_results: BTreeSet<EffectId>,
    dispatch_cancelled: Vec<CancelEffect>,
}

pub struct Store<R: Reducer> {
    inner: InnerLock<R>,
}

impl<R: Reducer> Store<R> {
    pub fn new(reducer: R, initial_state: R::State) -> Self {
        Self {
            inner: InnerLock::new(Inner {
                reducer,
                snapshot: Snapshot {
                    revision: 0,
                    state: initial_state,
                    closed: false,
                },
                tracker: EffectTracker::new(),
                observers: BTreeMap::new(),
                next_observer_id: 0,
                queue: VecDeque::new(),
                dispatching: false,
                pending_results: BTreeSet::new(),
                dispatch_cancelled: Vec::new(),
            }),
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn lock_inner(&self) -> InnerGuard<'_, R> {
        match self.inner.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        }
    }

    #[cfg(target_arch = "wasm32")]
    fn lock_inner(&self) -> InnerGuard<'_, R> {
        self.inner.borrow_mut()
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn lock_inner_mut(&self) -> InnerGuard<'_, R> {
        match self.inner.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        }
    }

    #[cfg(target_arch = "wasm32")]
    fn lock_inner_mut(&self) -> InnerGuard<'_, R> {
        self.inner.borrow_mut()
    }

    pub fn snapshot(&self) -> Snapshot<R::State> {
        self.lock_inner().snapshot.clone()
    }

    pub fn active_effect_ids(&self) -> Vec<EffectId> {
        self.lock_inner().tracker.active_ids()
    }

    pub fn is_closed(&self) -> bool {
        self.lock_inner().snapshot.closed
    }

    pub fn add_observer(&self, observer: impl Observer<R::State> + 'static) -> ObserverId {
        let mut inner = self.lock_inner_mut();
        let id = ObserverId {
            value: inner.next_observer_id,
        };
        inner.next_observer_id = inner.next_observer_id.saturating_add(1);
        #[cfg(not(target_arch = "wasm32"))]
        {
            inner.observers.insert(id, Arc::new(observer));
        }
        #[cfg(target_arch = "wasm32")]
        {
            inner.observers.insert(id, Rc::new(observer));
        }
        id
    }

    pub fn remove_observer(&self, id: ObserverId) -> bool {
        self.lock_inner_mut().observers.remove(&id).is_some()
    }

    pub fn dispatch(&self, event: R::Event) -> DispatchResult<R> {
        self.dispatch_queued(QueuedEvent {
            event,
            result_effect_id: None,
        })
    }

    fn dispatch_queued(&self, queued: QueuedEvent<R>) -> DispatchResult<R> {
        {
            let mut inner = self.lock_inner_mut();
            if inner.snapshot.closed {
                return Err(StoreError::Core(CoreError::ScreenClosed));
            }
            if inner.dispatching {
                if let Some(result_id) = &queued.result_effect_id {
                    if inner.pending_results.contains(result_id) {
                        let snapshot = inner.snapshot.clone();
                        return Ok(DispatchOutcome {
                            snapshot,
                            effects: Vec::new(),
                            cancelled_effects: Vec::new(),
                            ignored: true,
                        });
                    }
                    inner.pending_results.insert(result_id.clone());
                }
                inner.queue.push_back(queued);
                let snapshot = inner.snapshot.clone();
                return Ok(DispatchOutcome {
                    snapshot,
                    effects: Vec::new(),
                    cancelled_effects: Vec::new(),
                    ignored: false,
                });
            }
            inner.dispatching = true;
            inner.dispatch_cancelled.clear();
            inner.queue.push_back(queued);
        }

        let mut accumulated: Vec<R::Effect> = Vec::new();
        let mut registered_ids: Vec<EffectId> = Vec::new();
        loop {
            let queued_opt = {
                let mut inner = self.lock_inner_mut();
                inner.queue.pop_front()
            };
            let Some(queued) = queued_opt else {
                break;
            };
            match self.process_one(queued) {
                Ok((snapshot, effects)) => {
                    for effect in &effects {
                        registered_ids.push(effect.effect_id().clone());
                    }
                    accumulated.extend(effects);
                    self.notify(&snapshot);
                }
                Err(err) => {
                    {
                        let mut inner = self.lock_inner_mut();
                        inner.dispatching = false;
                        inner.queue.clear();
                        inner.pending_results.clear();
                        inner.dispatch_cancelled.clear();
                        for id in &registered_ids {
                            inner.tracker.complete(id);
                        }
                    }
                    return Err(err);
                }
            }
        }

        let (snapshot, cancelled) = {
            let mut inner = self.lock_inner_mut();
            inner.dispatching = false;
            inner.pending_results.clear();
            let cancelled = std::mem::take(&mut inner.dispatch_cancelled);
            (inner.snapshot.clone(), cancelled)
        };
        let cancelled_ids: BTreeSet<EffectId> = cancelled
            .iter()
            .map(|cancelled| cancelled.effect_id.clone())
            .collect();
        let effects: Vec<R::Effect> = accumulated
            .into_iter()
            .filter(|effect| !cancelled_ids.contains(effect.effect_id()))
            .collect();
        Ok(DispatchOutcome {
            snapshot,
            effects,
            cancelled_effects: cancelled,
            ignored: false,
        })
    }

    pub fn dispatch_effect_result(
        &self,
        effect_id: &EffectId,
        event: R::Event,
    ) -> DispatchResult<R> {
        let stale = {
            let inner = self.lock_inner();
            inner.snapshot.closed
                || !inner.tracker.is_active(effect_id)
                || inner.pending_results.contains(effect_id)
        };
        if stale {
            return Ok(DispatchOutcome {
                snapshot: self.snapshot(),
                effects: Vec::new(),
                cancelled_effects: Vec::new(),
                ignored: true,
            });
        }
        self.dispatch_queued(QueuedEvent {
            event,
            result_effect_id: Some(effect_id.clone()),
        })
    }

    pub fn dispatch_api_response<P: ResponseParser<R::Event>>(
        &self,
        response: &ApiResponse,
        parser: &P,
    ) -> DispatchResult<R> {
        let stale = {
            let inner = self.lock_inner();
            inner.snapshot.closed
                || !inner.tracker.is_active(&response.effect_id)
                || inner.pending_results.contains(&response.effect_id)
        };
        if stale {
            return Ok(DispatchOutcome {
                snapshot: self.snapshot(),
                effects: Vec::new(),
                cancelled_effects: Vec::new(),
                ignored: true,
            });
        }
        let event = parser.parse_response(response)?;
        self.dispatch_queued(QueuedEvent {
            event,
            result_effect_id: Some(response.effect_id.clone()),
        })
    }

    pub fn close_screen(&self) -> DispatchOutcome<R::State, R::Effect> {
        let (snapshot, cancelled) = {
            let mut inner = self.lock_inner_mut();
            if inner.snapshot.closed {
                return DispatchOutcome {
                    snapshot: inner.snapshot.clone(),
                    effects: Vec::new(),
                    cancelled_effects: Vec::new(),
                    ignored: true,
                };
            }
            inner.snapshot.closed = true;
            inner.queue.clear();
            inner.pending_results.clear();
            let cancelled = inner.tracker.cancel_all();
            if inner.dispatching {
                inner.dispatch_cancelled.extend(cancelled.iter().cloned());
            }
            inner.snapshot.revision = inner.snapshot.revision.saturating_add(1);
            (inner.snapshot.clone(), cancelled)
        };
        self.notify(&snapshot);
        DispatchOutcome {
            snapshot,
            effects: Vec::new(),
            cancelled_effects: cancelled,
            ignored: false,
        }
    }

    fn process_one(&self, queued: QueuedEvent<R>) -> TransitionStep<R> {
        let mut inner = self.lock_inner_mut();
        let result_effect_id = queued.result_effect_id.clone();
        let transition = match inner.reducer.reduce(&inner.snapshot.state, queued.event) {
            Ok(transition) => transition,
            Err(err) => {
                if let Some(id) = &result_effect_id {
                    inner.pending_results.remove(id);
                }
                return Err(StoreError::Reducer(err));
            }
        };
        let mut registered: Vec<EffectId> = Vec::new();
        for effect in &transition.effects {
            let id = effect.effect_id().clone();
            if let Err(err) = inner.tracker.register(id.clone()) {
                for registered_id in &registered {
                    inner.tracker.complete(registered_id);
                }
                if let Some(result_id) = &result_effect_id {
                    inner.pending_results.remove(result_id);
                }
                return Err(StoreError::Core(err));
            }
            registered.push(id);
        }
        if let Some(result_id) = &result_effect_id {
            inner.pending_results.remove(result_id);
            inner.tracker.complete(result_id);
        }
        inner.snapshot.state = transition.state;
        inner.snapshot.revision = inner.snapshot.revision.saturating_add(1);
        Ok((inner.snapshot.clone(), transition.effects))
    }

    fn notify(&self, snapshot: &Snapshot<R::State>) {
        let observers: Vec<ObserverPtr<R::State>> = {
            let inner = self.lock_inner();
            inner.observers.values().cloned().collect()
        };
        for observer in observers {
            observer.on_snapshot(snapshot);
        }
    }
}
