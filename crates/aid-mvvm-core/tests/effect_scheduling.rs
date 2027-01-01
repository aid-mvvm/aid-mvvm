// Tests for declarative effect scheduling, priority ordering, cancellation, and priority changes.

use aid_mvvm_core::effect::{
    EffectId, EffectMetadata, EffectPriority, EffectPriorityChange, EffectSchedule, EffectTracker,
    HasEffectId, ScreenId, reconcile_screen_effects_on_back,
};
use aid_mvvm_core::reducer::{Reducer, Transition};
use aid_mvvm_core::store::{Snapshot, Store};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

fn eid(value: &str) -> Result<EffectId, Box<dyn std::error::Error>> {
    Ok(EffectId::new(value)?)
}

fn sid(value: &str) -> Result<ScreenId, Box<dyn std::error::Error>> {
    Ok(ScreenId::new(value)?)
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct TestState {
    items: Vec<String>,
    last_query: Option<String>,
    last_error: Option<String>,
}

impl TestState {
    fn initial() -> Self {
        Self {
            items: Vec::new(),
            last_query: None,
            last_error: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Spec {
    effect_id: String,
    query: String,
    priority: EffectPriority,
    screen_id: Option<String>,
    prerequisite_effect_ids: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum TestEvent {
    Request {
        effect_id: String,
        query: String,
        priority: EffectPriority,
        screen_id: Option<String>,
        prerequisite_effect_ids: Vec<String>,
    },
    Batch {
        specs: Vec<Spec>,
    },
    Succeed {
        items: Vec<String>,
    },
    Fail {
        reason: String,
    },
    Cancel {
        effect_id: String,
    },
    Promote {
        effect_id: String,
        priority: EffectPriority,
        clear_prerequisites: bool,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum TestEffect {
    Fetch {
        effect_id: EffectId,
        query: String,
        schedule: EffectSchedule,
    },
}

impl HasEffectId for TestEffect {
    fn effect_id(&self) -> &EffectId {
        match self {
            TestEffect::Fetch { effect_id, .. } => effect_id,
        }
    }

    fn effect_schedule(&self) -> EffectSchedule {
        match self {
            TestEffect::Fetch { schedule, .. } => schedule.clone(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum TestError {
    EmptyQuery,
}

#[allow(dead_code)]
fn make_schedule(
    priority: EffectPriority,
    screen_id: Option<String>,
    prerequisite_effect_ids: Vec<String>,
) -> Result<EffectSchedule, Box<dyn std::error::Error>> {
    let mut schedule = EffectSchedule::new(priority).with_prerequisites(
        prerequisite_effect_ids
            .into_iter()
            .map(|id| eid(&id))
            .collect::<Result<Vec<_>, _>>()?,
    );
    if let Some(screen) = screen_id {
        schedule = schedule.with_screen_id(sid(&screen)?);
    }
    Ok(schedule)
}

struct TestReducer;

impl Reducer for TestReducer {
    type State = TestState;
    type Event = TestEvent;
    type Effect = TestEffect;
    type Error = TestError;

    fn reduce(
        &self,
        state: &Self::State,
        event: Self::Event,
    ) -> Result<Transition<Self::State, Self::Effect>, Self::Error> {
        let mut next = state.clone();
        match event {
            TestEvent::Request {
                effect_id: raw_id,
                query,
                priority,
                screen_id,
                prerequisite_effect_ids,
            } => {
                if query.trim().is_empty() {
                    return Err(TestError::EmptyQuery);
                }
                next.last_query = Some(query.clone());
                let mut schedule = EffectSchedule::new(priority).with_prerequisites(
                    prerequisite_effect_ids
                        .into_iter()
                        .map(|id| EffectId::new(&id).unwrap_or(EffectId { value: id })),
                );
                if let Some(screen) = screen_id {
                    schedule = schedule.with_screen_id(
                        ScreenId::new(&screen).unwrap_or(ScreenId { value: screen }),
                    );
                }
                Ok(Transition::new(
                    next,
                    vec![TestEffect::Fetch {
                        effect_id: EffectId::new(&raw_id).unwrap_or(EffectId { value: raw_id }),
                        query,
                        schedule,
                    }],
                ))
            }
            TestEvent::Batch { specs } => {
                if specs.iter().any(|spec| spec.query.trim().is_empty()) {
                    return Err(TestError::EmptyQuery);
                }
                if let Some(last) = specs.last() {
                    next.last_query = Some(last.query.clone());
                }
                let effects = specs
                    .into_iter()
                    .map(|spec| {
                        let mut schedule = EffectSchedule::new(spec.priority).with_prerequisites(
                            spec.prerequisite_effect_ids
                                .into_iter()
                                .map(|id| EffectId::new(&id).unwrap_or(EffectId { value: id })),
                        );
                        if let Some(screen) = spec.screen_id {
                            schedule = schedule.with_screen_id(
                                ScreenId::new(&screen).unwrap_or(ScreenId { value: screen }),
                            );
                        }
                        TestEffect::Fetch {
                            effect_id: EffectId::new(&spec.effect_id).unwrap_or(EffectId {
                                value: spec.effect_id,
                            }),
                            query: spec.query,
                            schedule,
                        }
                    })
                    .collect();
                Ok(Transition::new(next, effects))
            }
            TestEvent::Succeed { items } => {
                next.items = items;
                next.last_error = None;
                Ok(Transition::new(next, Vec::new()))
            }
            TestEvent::Fail { reason } => {
                next.last_error = Some(reason);
                Ok(Transition::new(next, Vec::new()))
            }
            TestEvent::Cancel { effect_id: raw_id } => Ok(Transition::new(next, Vec::new())
                .with_cancelled_effects(vec![
                    EffectId::new(&raw_id).unwrap_or(EffectId { value: raw_id }),
                ])),
            TestEvent::Promote {
                effect_id: raw_id,
                priority,
                clear_prerequisites,
            } => Ok(
                Transition::new(next, Vec::new()).with_priority_changes(vec![
                    EffectPriorityChange {
                        effect_id: EffectId::new(&raw_id).unwrap_or(EffectId { value: raw_id }),
                        priority,
                        clear_prerequisites,
                    },
                ]),
            ),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct SimpleState {
    count: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum SimpleEvent {
    Ping { effect_id: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct SimpleEffect {
    effect_id: EffectId,
}

impl HasEffectId for SimpleEffect {
    fn effect_id(&self) -> &EffectId {
        &self.effect_id
    }
}

struct SimpleReducer;

impl Reducer for SimpleReducer {
    type State = SimpleState;
    type Event = SimpleEvent;
    type Effect = SimpleEffect;
    type Error = TestError;

    fn reduce(
        &self,
        state: &Self::State,
        event: Self::Event,
    ) -> Result<Transition<Self::State, Self::Effect>, Self::Error> {
        let mut next = state.clone();
        match event {
            SimpleEvent::Ping { effect_id: raw_id } => {
                next.count = next.count.saturating_add(1);
                Ok(Transition::new(
                    next,
                    vec![SimpleEffect {
                        effect_id: EffectId::new(&raw_id).unwrap_or(EffectId { value: raw_id }),
                    }],
                ))
            }
        }
    }
}

fn effect_ids(effects: &[TestEffect]) -> Vec<String> {
    effects
        .iter()
        .map(|effect| effect.effect_id().as_str().to_string())
        .collect()
}

fn metadata_for(store: &Store<TestReducer>, id: &EffectId) -> Option<EffectMetadata> {
    store
        .active_effect_metadata()
        .into_iter()
        .find(|metadata| &metadata.effect_id == id)
}

#[test]
fn priority_ordering_preserves_emission_order_for_ties() -> Result<(), Box<dyn std::error::Error>> {
    let store = Store::new(TestReducer, TestState::initial());
    let outcome = store.dispatch(TestEvent::Batch {
        specs: vec![
            Spec {
                effect_id: "bg-1".to_string(),
                query: "bg-1".to_string(),
                priority: EffectPriority::Background,
                screen_id: None,
                prerequisite_effect_ids: Vec::new(),
            },
            Spec {
                effect_id: "normal-1".to_string(),
                query: "normal-1".to_string(),
                priority: EffectPriority::Normal,
                screen_id: None,
                prerequisite_effect_ids: Vec::new(),
            },
            Spec {
                effect_id: "high-1".to_string(),
                query: "high-1".to_string(),
                priority: EffectPriority::High,
                screen_id: None,
                prerequisite_effect_ids: Vec::new(),
            },
            Spec {
                effect_id: "normal-2".to_string(),
                query: "normal-2".to_string(),
                priority: EffectPriority::Normal,
                screen_id: None,
                prerequisite_effect_ids: Vec::new(),
            },
            Spec {
                effect_id: "bg-2".to_string(),
                query: "bg-2".to_string(),
                priority: EffectPriority::Background,
                screen_id: None,
                prerequisite_effect_ids: Vec::new(),
            },
            Spec {
                effect_id: "high-2".to_string(),
                query: "high-2".to_string(),
                priority: EffectPriority::High,
                screen_id: None,
                prerequisite_effect_ids: Vec::new(),
            },
        ],
    })?;
    assert_eq!(
        effect_ids(&outcome.effects),
        vec!["high-1", "high-2", "normal-1", "normal-2", "bg-1", "bg-2"]
    );
    assert_eq!(outcome.effect_schedules.len(), 6);
    assert_eq!(outcome.effect_schedules[0].priority, EffectPriority::High);
    assert_eq!(outcome.effect_schedules[2].priority, EffectPriority::Normal);
    assert_eq!(
        outcome.effect_schedules[4].priority,
        EffectPriority::Background
    );
    Ok(())
}

#[test]
fn default_normal_priority_for_existing_impls() -> Result<(), Box<dyn std::error::Error>> {
    assert_eq!(EffectSchedule::default().priority, EffectPriority::Normal);
    assert!(EffectSchedule::default().is_default());
    let store = Store::new(SimpleReducer, SimpleState { count: 0 });
    let outcome = store.dispatch(SimpleEvent::Ping {
        effect_id: "eff-1".to_string(),
    })?;
    assert_eq!(outcome.effect_schedules.len(), 1);
    assert_eq!(outcome.effect_schedules[0].priority, EffectPriority::Normal);
    assert!(outcome.effect_schedules[0].is_default_schedule());
    Ok(())
}

#[test]
fn prerequisites_block_until_prerequisite_completes() -> Result<(), Box<dyn std::error::Error>> {
    let mut tracker = EffectTracker::new();
    let prerequisite = eid("eff-1")?;
    let waiting = eid("eff-2")?;
    tracker.register_with_schedule(
        prerequisite.clone(),
        EffectSchedule::new(EffectPriority::High),
    )?;
    tracker.register_with_schedule(
        waiting.clone(),
        EffectSchedule::new(EffectPriority::Normal).with_prerequisites(vec![prerequisite.clone()]),
    )?;
    assert!(!tracker.is_ready(&waiting));
    assert!(tracker.is_ready(&prerequisite));
    assert!(tracker.complete(&prerequisite));
    assert!(tracker.is_ready(&waiting));
    Ok(())
}

#[test]
fn prerequisites_unblock_on_cancel() -> Result<(), Box<dyn std::error::Error>> {
    let mut tracker = EffectTracker::new();
    let prerequisite = eid("eff-1")?;
    let waiting = eid("eff-2")?;
    tracker.register_with_schedule(
        prerequisite.clone(),
        EffectSchedule::new(EffectPriority::High),
    )?;
    tracker.register_with_schedule(
        waiting.clone(),
        EffectSchedule::new(EffectPriority::Normal).with_prerequisites(vec![prerequisite.clone()]),
    )?;
    assert!(!tracker.is_ready(&waiting));
    assert!(tracker.cancel(&prerequisite).is_some());
    assert!(tracker.is_ready(&waiting));
    Ok(())
}

#[test]
fn prerequisites_unblock_on_failure_result() -> Result<(), Box<dyn std::error::Error>> {
    let store = Store::new(TestReducer, TestState::initial());
    store.dispatch(TestEvent::Request {
        effect_id: "eff-1".to_string(),
        query: "one".to_string(),
        priority: EffectPriority::High,
        screen_id: None,
        prerequisite_effect_ids: Vec::new(),
    })?;
    store.dispatch(TestEvent::Request {
        effect_id: "eff-2".to_string(),
        query: "two".to_string(),
        priority: EffectPriority::Normal,
        screen_id: None,
        prerequisite_effect_ids: vec!["eff-1".to_string()],
    })?;
    let Some(waiting) = metadata_for(&store, &eid("eff-2")?) else {
        return Err("expected metadata for eff-2".into());
    };
    assert_eq!(waiting.prerequisite_effect_ids.len(), 1);
    store.dispatch_effect_result(
        &eid("eff-1")?,
        TestEvent::Fail {
            reason: "boom".to_string(),
        },
    )?;
    let Some(waiting) = metadata_for(&store, &eid("eff-2")?) else {
        return Err("expected metadata for eff-2".into());
    };
    assert!(waiting.prerequisite_effect_ids.is_empty());
    Ok(())
}

#[test]
fn individual_cancellation_deactivates_and_ignores_late_results()
-> Result<(), Box<dyn std::error::Error>> {
    let store = Store::new(TestReducer, TestState::initial());
    store.dispatch(TestEvent::Request {
        effect_id: "eff-1".to_string(),
        query: "one".to_string(),
        priority: EffectPriority::Normal,
        screen_id: None,
        prerequisite_effect_ids: Vec::new(),
    })?;
    assert_eq!(store.active_effect_ids().len(), 1);
    let outcome = store.dispatch(TestEvent::Cancel {
        effect_id: "eff-1".to_string(),
    })?;
    assert_eq!(outcome.cancelled_effects.len(), 1);
    assert_eq!(outcome.cancelled_effects[0].effect_id, eid("eff-1")?);
    assert!(store.active_effect_ids().is_empty());
    let late = store.dispatch_effect_result(
        &eid("eff-1")?,
        TestEvent::Succeed {
            items: vec!["late".to_string()],
        },
    )?;
    assert!(late.ignored);
    assert!(store.snapshot().state.items.is_empty());
    Ok(())
}

#[test]
fn priority_promotion_updates_metadata_and_clears_prerequisites()
-> Result<(), Box<dyn std::error::Error>> {
    let store = Store::new(TestReducer, TestState::initial());
    store.dispatch(TestEvent::Request {
        effect_id: "eff-1".to_string(),
        query: "one".to_string(),
        priority: EffectPriority::High,
        screen_id: None,
        prerequisite_effect_ids: Vec::new(),
    })?;
    store.dispatch(TestEvent::Request {
        effect_id: "eff-2".to_string(),
        query: "two".to_string(),
        priority: EffectPriority::Normal,
        screen_id: None,
        prerequisite_effect_ids: vec!["eff-1".to_string()],
    })?;
    let outcome = store.dispatch(TestEvent::Promote {
        effect_id: "eff-2".to_string(),
        priority: EffectPriority::High,
        clear_prerequisites: true,
    })?;
    assert_eq!(outcome.priority_changes.len(), 1);
    assert_eq!(outcome.priority_changes[0].priority, EffectPriority::High);
    let Some(metadata) = metadata_for(&store, &eid("eff-2")?) else {
        return Err("expected metadata for eff-2".into());
    };
    assert_eq!(metadata.priority, EffectPriority::High);
    assert!(metadata.prerequisite_effect_ids.is_empty());
    Ok(())
}

#[test]
fn reconcile_screen_effects_on_back_cancels_removed_and_promotes_visible()
-> Result<(), Box<dyn std::error::Error>> {
    let removed = sid("screen-1")?;
    let visible = sid("screen-2")?;
    let other = sid("screen-3")?;
    let active = vec![
        EffectMetadata::from_schedule(
            eid("eff-removed")?,
            EffectSchedule::new(EffectPriority::Normal).with_screen_id(removed.clone()),
        ),
        EffectMetadata::from_schedule(
            eid("eff-visible")?,
            EffectSchedule::new(EffectPriority::Normal)
                .with_screen_id(visible.clone())
                .with_prerequisites(vec![eid("eff-removed")?]),
        ),
        EffectMetadata::from_schedule(
            eid("eff-visible-high")?,
            EffectSchedule::new(EffectPriority::High).with_screen_id(visible.clone()),
        ),
        EffectMetadata::from_schedule(
            eid("eff-other")?,
            EffectSchedule::new(EffectPriority::Normal).with_screen_id(other),
        ),
    ];
    let (cancelled, promotions) =
        reconcile_screen_effects_on_back(&[removed], Some(&visible), &active);
    assert_eq!(cancelled, vec![eid("eff-removed")?]);
    assert_eq!(promotions.len(), 1);
    assert_eq!(promotions[0].effect_id, eid("eff-visible")?);
    assert_eq!(promotions[0].priority, EffectPriority::High);
    assert!(promotions[0].clear_prerequisites);
    Ok(())
}

#[test]
fn queued_reentrant_dispatch_cancels_and_ignores_stale_result()
-> Result<(), Box<dyn std::error::Error>> {
    let store = Arc::new(Store::new(TestReducer, TestState::initial()));
    let triggered = Arc::new(AtomicBool::new(false));
    let observer_store = Arc::clone(&store);
    let observer_triggered = Arc::clone(&triggered);
    store.add_observer(move |snapshot: &Snapshot<TestState>| {
        if snapshot.revision == 1 && !observer_triggered.load(Ordering::SeqCst) {
            observer_triggered.store(true, Ordering::SeqCst);
            let _ = observer_store.dispatch(TestEvent::Cancel {
                effect_id: "eff-1".to_string(),
            });
            if let Ok(id) = EffectId::new("eff-1") {
                let _ = observer_store.dispatch_effect_result(
                    &id,
                    TestEvent::Succeed {
                        items: vec!["late".to_string()],
                    },
                );
            }
        }
    });
    let outcome = store.dispatch(TestEvent::Request {
        effect_id: "eff-1".to_string(),
        query: "one".to_string(),
        priority: EffectPriority::Normal,
        screen_id: None,
        prerequisite_effect_ids: Vec::new(),
    })?;
    assert!(outcome.effects.is_empty());
    assert_eq!(outcome.cancelled_effects.len(), 1);
    assert!(store.active_effect_ids().is_empty());
    assert!(store.snapshot().state.items.is_empty());
    Ok(())
}

#[test]
fn queued_reentrant_dispatch_priority_change_reflects_in_effect_schedules()
-> Result<(), Box<dyn std::error::Error>> {
    let store = Arc::new(Store::new(TestReducer, TestState::initial()));
    let triggered = Arc::new(AtomicBool::new(false));
    let observer_store = Arc::clone(&store);
    let observer_triggered = Arc::clone(&triggered);
    store.add_observer(move |snapshot: &Snapshot<TestState>| {
        if snapshot.revision == 1 && !observer_triggered.load(Ordering::SeqCst) {
            observer_triggered.store(true, Ordering::SeqCst);
            let _ = observer_store.dispatch(TestEvent::Promote {
                effect_id: "eff-1".to_string(),
                priority: EffectPriority::High,
                clear_prerequisites: true,
            });
        }
    });
    let outcome = store.dispatch(TestEvent::Request {
        effect_id: "eff-1".to_string(),
        query: "one".to_string(),
        priority: EffectPriority::Normal,
        screen_id: None,
        prerequisite_effect_ids: Vec::new(),
    })?;
    assert_eq!(outcome.effects.len(), 1);
    assert_eq!(outcome.effect_schedules.len(), 1);
    assert_eq!(outcome.effect_schedules[0].priority, EffectPriority::High);
    assert!(outcome.priority_changes.is_empty());
    Ok(())
}

#[test]
fn queued_reentrant_dispatch_close_screen_cancels_everything()
-> Result<(), Box<dyn std::error::Error>> {
    let store = Arc::new(Store::new(TestReducer, TestState::initial()));
    let triggered = Arc::new(AtomicBool::new(false));
    let observer_store = Arc::clone(&store);
    let observer_triggered = Arc::clone(&triggered);
    store.add_observer(move |snapshot: &Snapshot<TestState>| {
        if snapshot.revision == 1 && !observer_triggered.load(Ordering::SeqCst) {
            observer_triggered.store(true, Ordering::SeqCst);
            observer_store.close_screen();
        }
    });
    let outcome = store.dispatch(TestEvent::Request {
        effect_id: "eff-1".to_string(),
        query: "one".to_string(),
        priority: EffectPriority::Normal,
        screen_id: None,
        prerequisite_effect_ids: Vec::new(),
    })?;
    assert!(outcome.effects.is_empty());
    assert_eq!(outcome.cancelled_effects.len(), 1);
    assert!(store.is_closed());
    assert!(store.active_effect_ids().is_empty());
    Ok(())
}

#[test]
fn close_screen_cancels_all_active_effects() -> Result<(), Box<dyn std::error::Error>> {
    let store = Store::new(TestReducer, TestState::initial());
    store.dispatch(TestEvent::Request {
        effect_id: "eff-1".to_string(),
        query: "one".to_string(),
        priority: EffectPriority::Normal,
        screen_id: None,
        prerequisite_effect_ids: Vec::new(),
    })?;
    store.dispatch(TestEvent::Request {
        effect_id: "eff-2".to_string(),
        query: "two".to_string(),
        priority: EffectPriority::Normal,
        screen_id: None,
        prerequisite_effect_ids: Vec::new(),
    })?;
    let outcome = store.close_screen();
    assert_eq!(outcome.cancelled_effects.len(), 2);
    assert!(store.active_effect_ids().is_empty());
    assert!(store.is_closed());
    Ok(())
}
