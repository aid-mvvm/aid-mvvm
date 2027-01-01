use crate::api::{ApiResponse, ResponseParser};
use crate::effect::{
    CancelEffect, EffectId, EffectMetadata, EffectPriorityChange, EffectTracker, HasEffectId,
};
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

#[cfg_attr(
    all(feature = "uniffi", not(target_arch = "wasm32")),
    derive(uniffi::Record)
)]
#[cfg_attr(all(feature = "wasm", target_arch = "wasm32"), derive(tsify::Tsify))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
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
pub struct DispatchOutcome<State, Effect, Error> {
    pub snapshot: Snapshot<State>,
    pub effects: Vec<Effect>,
    pub cancelled_effects: Vec<CancelEffect>,
    pub effect_schedules: Vec<EffectMetadata>,
    pub priority_changes: Vec<EffectPriorityChange>,
    pub ignored: bool,
    /// True when this call was enqueued because another dispatch was in progress.
    /// False when this call ran immediately, including when it drained queued events,
    /// and false when the outcome was ignored.
    pub queued: bool,
    pub later_errors: Vec<StoreError<Error>>,
}

pub type DispatchResult<R> = Result<
    DispatchOutcome<<R as Reducer>::State, <R as Reducer>::Effect, <R as Reducer>::Error>,
    StoreError<<R as Reducer>::Error>,
>;

enum ProcessStep<R: Reducer> {
    Committed {
        snapshot: Snapshot<R::State>,
        effects: Vec<R::Effect>,
    },
    SkippedClosed,
    SkippedStale,
    Failed(StoreError<R::Error>),
}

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
    dispatch_priority_changes: Vec<EffectPriorityChange>,
    notification_queue: VecDeque<Snapshot<R::State>>,
    notifying: bool,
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
                dispatch_priority_changes: Vec::new(),
                notification_queue: VecDeque::new(),
                notifying: false,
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

    pub fn snapshot(&self) -> Snapshot<R::State> {
        self.lock_inner().snapshot.clone()
    }

    pub fn active_effect_ids(&self) -> Vec<EffectId> {
        self.lock_inner().tracker.active_ids()
    }

    pub fn active_effect_metadata(&self) -> Vec<EffectMetadata> {
        self.lock_inner().tracker.active_metadata()
    }

    pub fn is_closed(&self) -> bool {
        self.lock_inner().snapshot.closed
    }

    pub fn add_observer(&self, observer: impl Observer<R::State> + 'static) -> ObserverId {
        let mut inner = self.lock_inner();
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
        self.lock_inner().observers.remove(&id).is_some()
    }

    pub fn dispatch(&self, event: R::Event) -> DispatchResult<R> {
        self.dispatch_queued(QueuedEvent {
            event,
            result_effect_id: None,
        })
    }

    fn dispatch_queued(&self, queued: QueuedEvent<R>) -> DispatchResult<R> {
        {
            let mut inner = self.lock_inner();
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
                            effect_schedules: Vec::new(),
                            priority_changes: Vec::new(),
                            ignored: true,
                            queued: false,
                            later_errors: Vec::new(),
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
                    effect_schedules: Vec::new(),
                    priority_changes: Vec::new(),
                    ignored: false,
                    queued: true,
                    later_errors: Vec::new(),
                });
            }
            inner.dispatching = true;
            inner.dispatch_cancelled.clear();
            if let Some(result_id) = &queued.result_effect_id {
                inner.pending_results.insert(result_id.clone());
            }
            inner.queue.push_back(queued);
        }

        let mut accumulated: Vec<R::Effect> = Vec::new();
        let mut later_errors: Vec<StoreError<R::Error>> = Vec::new();
        let mut first_error: Option<StoreError<R::Error>> = None;
        let mut first_skipped_stale = false;
        let mut any_commit = false;
        let mut is_first = true;
        loop {
            let queued_opt = {
                let mut inner = self.lock_inner();
                if inner.queue.is_empty() {
                    inner.dispatching = false;
                    None
                } else {
                    inner.queue.pop_front()
                }
            };
            let Some(queued) = queued_opt else {
                break;
            };
            match self.process_one(queued) {
                ProcessStep::Committed { snapshot, effects } => {
                    any_commit = true;
                    accumulated.extend(effects);
                    self.drain_notifications();
                    let _ = snapshot;
                }
                ProcessStep::SkippedClosed => {
                    if is_first {
                        first_error = Some(StoreError::Core(CoreError::ScreenClosed));
                    }
                }
                ProcessStep::SkippedStale => {
                    if is_first {
                        first_skipped_stale = true;
                    }
                }
                ProcessStep::Failed(err) => {
                    if is_first {
                        first_error = Some(err);
                    } else {
                        later_errors.push(err);
                    }
                }
            }
            is_first = false;
        }

        let (snapshot, cancelled, mut priority_changes) = {
            let mut inner = self.lock_inner();
            let cancelled = std::mem::take(&mut inner.dispatch_cancelled);
            let priority_changes = std::mem::take(&mut inner.dispatch_priority_changes);
            (inner.snapshot.clone(), cancelled, priority_changes)
        };
        if let Some(err) = first_error {
            if !any_commit {
                return Err(err);
            }
            later_errors.insert(0, err);
        }
        let cancelled_ids: BTreeSet<EffectId> = cancelled
            .iter()
            .map(|cancelled| cancelled.effect_id.clone())
            .collect();
        let mut paired: Vec<(R::Effect, EffectMetadata)> = Vec::new();
        for effect in accumulated
            .into_iter()
            .filter(|effect| !cancelled_ids.contains(effect.effect_id()))
        {
            let metadata = {
                let inner = self.lock_inner();
                match inner.tracker.metadata(effect.effect_id()) {
                    Some(metadata) => metadata.clone(),
                    None => EffectMetadata::from_schedule(
                        effect.effect_id().clone(),
                        effect.effect_schedule(),
                    ),
                }
            };
            paired.push((effect, metadata));
        }
        paired.sort_by_key(|a| a.1.priority);
        let emitted_ids: BTreeSet<EffectId> = paired
            .iter()
            .map(|(effect, _)| effect.effect_id().clone())
            .collect();
        priority_changes.retain(|change| {
            !cancelled_ids.contains(&change.effect_id) && !emitted_ids.contains(&change.effect_id)
        });
        let (effects, effect_schedules): (Vec<R::Effect>, Vec<EffectMetadata>) =
            paired.into_iter().unzip();
        Ok(DispatchOutcome {
            snapshot,
            effects,
            cancelled_effects: cancelled,
            effect_schedules,
            priority_changes,
            ignored: first_skipped_stale && !any_commit,
            queued: false,
            later_errors,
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
                effect_schedules: Vec::new(),
                priority_changes: Vec::new(),
                ignored: true,
                queued: false,
                later_errors: Vec::new(),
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
                effect_schedules: Vec::new(),
                priority_changes: Vec::new(),
                ignored: true,
                queued: false,
                later_errors: Vec::new(),
            });
        }
        let event = parser.parse_response(response)?;
        self.dispatch_queued(QueuedEvent {
            event,
            result_effect_id: Some(response.effect_id.clone()),
        })
    }

    pub fn close_screen(&self) -> DispatchOutcome<R::State, R::Effect, R::Error> {
        let (snapshot, cancelled) = {
            let mut inner = self.lock_inner();
            if inner.snapshot.closed {
                return DispatchOutcome {
                    snapshot: inner.snapshot.clone(),
                    effects: Vec::new(),
                    cancelled_effects: Vec::new(),
                    effect_schedules: Vec::new(),
                    priority_changes: Vec::new(),
                    ignored: true,
                    queued: false,
                    later_errors: Vec::new(),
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
            let snapshot = inner.snapshot.clone();
            inner.notification_queue.push_back(snapshot.clone());
            (snapshot, cancelled)
        };
        self.drain_notifications();
        DispatchOutcome {
            snapshot,
            effects: Vec::new(),
            cancelled_effects: cancelled,
            effect_schedules: Vec::new(),
            priority_changes: Vec::new(),
            ignored: false,
            queued: false,
            later_errors: Vec::new(),
        }
    }

    fn process_one(&self, queued: QueuedEvent<R>) -> ProcessStep<R> {
        let mut inner = self.lock_inner();
        let result_effect_id = queued.result_effect_id.clone();
        if inner.snapshot.closed {
            if let Some(id) = &result_effect_id {
                inner.pending_results.remove(id);
            }
            return ProcessStep::SkippedClosed;
        }
        if let Some(id) = &result_effect_id
            && !inner.tracker.is_active(id)
        {
            inner.pending_results.remove(id);
            return ProcessStep::SkippedStale;
        }
        let (transition, cancelled_ids) = match inner
            .reducer
            .reduce_with_cancellations(&inner.snapshot.state, queued.event)
        {
            Ok(result) => result,
            Err(err) => {
                if let Some(id) = &result_effect_id {
                    inner.pending_results.remove(id);
                }
                return ProcessStep::Failed(StoreError::Reducer(err));
            }
        };
        let mut merged_cancelled: Vec<EffectId> = Vec::new();
        for id in transition
            .cancelled_effects
            .iter()
            .chain(cancelled_ids.iter())
        {
            if !merged_cancelled.contains(id) {
                merged_cancelled.push(id.clone());
            }
        }
        let mut registered: Vec<EffectId> = Vec::new();
        for effect in &transition.effects {
            let id = effect.effect_id().clone();
            if let Err(err) = inner
                .tracker
                .register_with_schedule(id.clone(), effect.effect_schedule())
            {
                for registered_id in &registered {
                    inner.tracker.complete(registered_id);
                }
                if let Some(result_id) = &result_effect_id {
                    inner.pending_results.remove(result_id);
                }
                return ProcessStep::Failed(StoreError::Core(err));
            }
            registered.push(id);
        }
        if let Some(result_id) = &result_effect_id {
            inner.pending_results.remove(result_id);
            inner.tracker.complete(result_id);
        }
        for effect_id in &merged_cancelled {
            if let Some(cancelled_effect) = inner.tracker.cancel(effect_id) {
                inner.dispatch_cancelled.push(cancelled_effect);
            }
            inner
                .dispatch_priority_changes
                .retain(|change| &change.effect_id != effect_id);
        }
        for change in &transition.priority_changes {
            if inner.tracker.change_priority(change).is_some() {
                inner
                    .dispatch_priority_changes
                    .retain(|existing| existing.effect_id != change.effect_id);
                inner.dispatch_priority_changes.push(change.clone());
            }
        }
        inner.snapshot.state = transition.state;
        inner.snapshot.revision = inner.snapshot.revision.saturating_add(1);
        let snapshot = inner.snapshot.clone();
        inner.notification_queue.push_back(snapshot.clone());
        ProcessStep::Committed {
            snapshot,
            effects: transition.effects,
        }
    }

    fn drain_notifications(&self) {
        {
            let mut inner = self.lock_inner();
            if inner.notifying || inner.notification_queue.is_empty() {
                return;
            }
            inner.notifying = true;
        }
        loop {
            let next = {
                let mut inner = self.lock_inner();
                match inner.notification_queue.pop_front() {
                    Some(snapshot) => snapshot,
                    None => {
                        inner.notifying = false;
                        break;
                    }
                }
            };
            let observers: Vec<ObserverPtr<R::State>> = {
                let inner = self.lock_inner();
                inner.observers.values().cloned().collect()
            };
            for observer in observers {
                observer.on_snapshot(&next);
            }
        }
    }
}
