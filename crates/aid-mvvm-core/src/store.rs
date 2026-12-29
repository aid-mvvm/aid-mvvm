use crate::api::{ApiResponse, ResponseParser};
use crate::effect::{CancelEffect, EffectId, EffectTracker, HasEffectId};
use crate::error::{CoreError, StoreError};
use crate::reducer::Reducer;
use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::collections::{BTreeMap, VecDeque};
use std::rc::Rc;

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

pub trait Observer<State> {
    fn on_snapshot(&self, snapshot: &Snapshot<State>);
}

impl<S, F> Observer<S> for F
where
    F: Fn(&Snapshot<S>),
{
    fn on_snapshot(&self, snapshot: &Snapshot<S>) {
        self(snapshot);
    }
}

struct Inner<R: Reducer> {
    reducer: R,
    snapshot: Snapshot<R::State>,
    tracker: EffectTracker,
    observers: BTreeMap<ObserverId, Rc<dyn Observer<R::State>>>,
    next_observer_id: u32,
    queue: VecDeque<R::Event>,
    dispatching: bool,
}

pub struct Store<R: Reducer> {
    inner: RefCell<Inner<R>>,
}

impl<R: Reducer> Store<R> {
    pub fn new(reducer: R, initial_state: R::State) -> Self {
        Self {
            inner: RefCell::new(Inner {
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
            }),
        }
    }

    pub fn snapshot(&self) -> Snapshot<R::State> {
        self.inner.borrow().snapshot.clone()
    }

    pub fn active_effect_ids(&self) -> Vec<EffectId> {
        self.inner.borrow().tracker.active_ids()
    }

    pub fn is_closed(&self) -> bool {
        self.inner.borrow().snapshot.closed
    }

    pub fn add_observer(&self, observer: impl Observer<R::State> + 'static) -> ObserverId {
        let mut inner = self.inner.borrow_mut();
        let id = ObserverId {
            value: inner.next_observer_id,
        };
        inner.next_observer_id = inner.next_observer_id.saturating_add(1);
        inner.observers.insert(id, Rc::new(observer));
        id
    }

    pub fn remove_observer(&self, id: ObserverId) -> bool {
        self.inner.borrow_mut().observers.remove(&id).is_some()
    }

    pub fn dispatch(&self, event: R::Event) -> DispatchResult<R> {
        {
            let inner = self.inner.borrow();
            if inner.snapshot.closed {
                return Err(StoreError::Core(CoreError::ScreenClosed));
            }
            if inner.dispatching {
                let snapshot = inner.snapshot.clone();
                drop(inner);
                self.inner.borrow_mut().queue.push_back(event);
                return Ok(DispatchOutcome {
                    snapshot,
                    effects: Vec::new(),
                    cancelled_effects: Vec::new(),
                    ignored: false,
                });
            }
        }
        self.inner.borrow_mut().dispatching = true;
        self.inner.borrow_mut().queue.push_back(event);
        let mut accumulated: Vec<R::Effect> = Vec::new();
        loop {
            let event_opt = self.inner.borrow_mut().queue.pop_front();
            let Some(event) = event_opt else {
                break;
            };
            match self.process_one(event) {
                Ok((snapshot, effects)) => {
                    accumulated.extend(effects);
                    self.notify(&snapshot);
                }
                Err(err) => {
                    let mut inner = self.inner.borrow_mut();
                    inner.dispatching = false;
                    inner.queue.clear();
                    return Err(err);
                }
            }
        }
        self.inner.borrow_mut().dispatching = false;
        Ok(DispatchOutcome {
            snapshot: self.snapshot(),
            effects: accumulated,
            cancelled_effects: Vec::new(),
            ignored: false,
        })
    }

    pub fn dispatch_effect_result(
        &self,
        effect_id: &EffectId,
        event: R::Event,
    ) -> DispatchResult<R> {
        let stale = {
            let inner = self.inner.borrow();
            inner.snapshot.closed || !inner.tracker.is_active(effect_id)
        };
        if stale {
            return Ok(DispatchOutcome {
                snapshot: self.snapshot(),
                effects: Vec::new(),
                cancelled_effects: Vec::new(),
                ignored: true,
            });
        }
        self.inner.borrow_mut().tracker.complete(effect_id);
        self.dispatch(event)
    }

    pub fn dispatch_api_response<P: ResponseParser<R::Event>>(
        &self,
        response: &ApiResponse,
        parser: &P,
    ) -> DispatchResult<R> {
        let stale = {
            let inner = self.inner.borrow();
            inner.snapshot.closed || !inner.tracker.is_active(&response.effect_id)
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
        self.inner
            .borrow_mut()
            .tracker
            .complete(&response.effect_id);
        self.dispatch(event)
    }

    pub fn close_screen(&self) -> DispatchOutcome<R::State, R::Effect> {
        let (snapshot, cancelled_effects) = {
            let mut inner = self.inner.borrow_mut();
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
            let cancelled = inner.tracker.cancel_all();
            inner.snapshot.revision = inner.snapshot.revision.saturating_add(1);
            (inner.snapshot.clone(), cancelled)
        };
        self.notify(&snapshot);
        DispatchOutcome {
            snapshot,
            effects: Vec::new(),
            cancelled_effects,
            ignored: false,
        }
    }

    fn process_one(&self, event: R::Event) -> TransitionStep<R> {
        let mut inner = self.inner.borrow_mut();
        let transition = inner
            .reducer
            .reduce(&inner.snapshot.state, event)
            .map_err(StoreError::Reducer)?;
        let mut registered: Vec<EffectId> = Vec::new();
        for effect in &transition.effects {
            let id = effect.effect_id().clone();
            if let Err(err) = inner.tracker.register(id.clone()) {
                for registered_id in &registered {
                    inner.tracker.complete(registered_id);
                }
                return Err(StoreError::Core(err));
            }
            registered.push(id);
        }
        inner.snapshot.state = transition.state;
        inner.snapshot.revision = inner.snapshot.revision.saturating_add(1);
        Ok((inner.snapshot.clone(), transition.effects))
    }

    fn notify(&self, snapshot: &Snapshot<R::State>) {
        let observers: Vec<Rc<dyn Observer<R::State>>> =
            self.inner.borrow().observers.values().cloned().collect();
        for observer in observers {
            observer.on_snapshot(snapshot);
        }
    }
}
