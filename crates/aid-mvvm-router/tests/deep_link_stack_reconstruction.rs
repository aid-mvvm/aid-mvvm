// Deep-link stack reconstruction, ReplaceStack, guarded stacks, and coordinator tests.

use aid_mvvm_core::{EffectId, EffectPriority};
use aid_mvvm_router::{
    CoordinatorError, CoordinatorId, CoordinatorOutcome, CoordinatorTree, GuardError,
    NavigationEvent, NavigationGuard, NavigationGuardDecision, NavigationRoot, NavigationStack,
    NavigationState, NavigationTransition, NavigationTransitionKind, Route, RouterError,
    SerializedRoute, TabId, TabStack, assign_screen_ids, evaluate_stack_guards,
    resolve_deep_link_stack, resolve_deep_link_stack_with_limit, resolve_route_stack,
    resolve_route_stack_with_limit,
};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
enum TestRoute {
    Root,
    Section(String),
    Category(String),
    Item(String),
    CycleA,
    CycleB,
    Unbounded(u32),
}

impl Route for TestRoute {
    fn parent_route(&self) -> Option<Self> {
        match self {
            Self::Root => None,
            Self::Section(_) => Some(Self::Root),
            Self::Category(id) => Some(Self::Section(id.clone())),
            Self::Item(id) => Some(Self::Category(id.clone())),
            Self::CycleA => Some(Self::CycleB),
            Self::CycleB => Some(Self::CycleA),
            Self::Unbounded(n) => Some(Self::Unbounded(n.saturating_add(1))),
        }
    }

    fn to_serialized(&self) -> SerializedRoute {
        let path = match self {
            Self::Root => "/root".to_string(),
            Self::Section(id) => format!("/section/{id}"),
            Self::Category(id) => format!("/category/{id}"),
            Self::Item(id) => format!("/item/{id}"),
            Self::CycleA => "/cycle-a".to_string(),
            Self::CycleB => "/cycle-b".to_string(),
            Self::Unbounded(n) => format!("/unbounded/{n}"),
        };
        SerializedRoute {
            path,
            params: Vec::new(),
        }
    }

    fn from_serialized(serialized: &SerializedRoute) -> Result<Self, RouterError> {
        let path = serialized.path.as_str();
        if path == "/root" {
            return Ok(Self::Root);
        }
        if let Some(id) = path.strip_prefix("/section/") {
            return Ok(Self::Section(id.to_string()));
        }
        if let Some(id) = path.strip_prefix("/category/") {
            return Ok(Self::Category(id.to_string()));
        }
        if let Some(id) = path.strip_prefix("/item/") {
            return Ok(Self::Item(id.to_string()));
        }
        if path == "/cycle-a" {
            return Ok(Self::CycleA);
        }
        if path == "/cycle-b" {
            return Ok(Self::CycleB);
        }
        if let Some(rest) = path.strip_prefix("/unbounded/")
            && let Ok(n) = rest.parse::<u32>()
        {
            return Ok(Self::Unbounded(n));
        }
        Err(RouterError::UnknownRoute {
            path: serialized.path.clone(),
        })
    }
}

struct DenyRouteGuard {
    denied: TestRoute,
}

impl NavigationGuard<TestRoute> for DenyRouteGuard {
    fn evaluate(
        &self,
        _coordinator_id: &CoordinatorId,
        route: &TestRoute,
        _state: &NavigationState<TestRoute>,
    ) -> NavigationGuardDecision<TestRoute> {
        if *route == self.denied {
            NavigationGuardDecision::Deny {
                reason: "denied".to_string(),
            }
        } else {
            NavigationGuardDecision::Allow
        }
    }
}

struct RedirectRouteGuard {
    from: TestRoute,
    to: TestRoute,
}

impl NavigationGuard<TestRoute> for RedirectRouteGuard {
    fn evaluate(
        &self,
        _coordinator_id: &CoordinatorId,
        route: &TestRoute,
        _state: &NavigationState<TestRoute>,
    ) -> NavigationGuardDecision<TestRoute> {
        if *route == self.from {
            NavigationGuardDecision::Redirect {
                destination: self.to.clone(),
            }
        } else {
            NavigationGuardDecision::Allow
        }
    }
}

fn coordinator_id() -> Result<CoordinatorId, Box<dyn std::error::Error>> {
    Ok(CoordinatorId::new("root")?)
}

#[test]
fn hierarchical_stack_reconstruction_from_deep_link() -> Result<(), Box<dyn std::error::Error>> {
    let stack = resolve_deep_link_stack::<TestRoute>("/item/42")?;
    assert_eq!(
        stack.routes,
        vec![
            TestRoute::Root,
            TestRoute::Section("42".to_string()),
            TestRoute::Category("42".to_string()),
            TestRoute::Item("42".to_string()),
        ]
    );
    Ok(())
}

#[test]
fn cycle_and_depth_rejection() -> Result<(), Box<dyn std::error::Error>> {
    match resolve_route_stack::<TestRoute>(TestRoute::CycleA) {
        Err(aid_mvvm_router::DeepLinkError::CycleDetected { .. }) => {}
        _ => return Err("expected cycle detection".into()),
    }
    match resolve_route_stack_with_limit(TestRoute::Unbounded(0), 3) {
        Err(aid_mvvm_router::DeepLinkError::HierarchyTooDeep { max_depth }) => {
            assert_eq!(max_depth, 3);
        }
        _ => return Err("expected hierarchy too deep".into()),
    }
    match resolve_deep_link_stack_with_limit::<TestRoute>("/item/1", 0) {
        Err(aid_mvvm_router::DeepLinkError::HierarchyTooDeep { .. }) => {}
        _ => return Err("expected hierarchy too deep for zero depth".into()),
    }
    Ok(())
}

#[test]
fn replace_stack_clears_modals_on_plain_stack() -> Result<(), Box<dyn std::error::Error>> {
    let state = NavigationState::with_root(TestRoute::Root);
    let with_modal = aid_mvvm_router::reduce_navigation(
        &state,
        NavigationEvent::PresentModal {
            route: TestRoute::Item("1".to_string()),
            presentation: aid_mvvm_router::ModalPresentation::Sheet,
        },
    )?;
    assert_eq!(with_modal.modals.len(), 1);
    let replaced = aid_mvvm_router::reduce_navigation(
        &with_modal,
        NavigationEvent::ReplaceStack {
            routes: vec![
                TestRoute::Root,
                TestRoute::Section("2".to_string()),
                TestRoute::Item("2".to_string()),
            ],
        },
    )?;
    assert!(replaced.modals.is_empty());
    assert_eq!(replaced.active_route()?, &TestRoute::Item("2".to_string()));
    Ok(())
}

#[test]
fn replace_stack_on_tabs_leaves_other_tabs_untouched() -> Result<(), Box<dyn std::error::Error>> {
    let tab_one = TabId {
        value: "tab-1".to_string(),
    };
    let tab_two = TabId {
        value: "tab-2".to_string(),
    };
    let state = NavigationState {
        root: NavigationRoot::Tabs {
            active_tab: tab_one.clone(),
            tabs: vec![
                TabStack {
                    id: tab_one.clone(),
                    stack: NavigationStack::from_routes(vec![TestRoute::Root])?,
                },
                TabStack {
                    id: tab_two.clone(),
                    stack: NavigationStack::from_routes(vec![
                        TestRoute::Root,
                        TestRoute::Section("9".to_string()),
                    ])?,
                },
            ],
        },
        modals: Vec::new(),
    };
    let with_modal = aid_mvvm_router::reduce_navigation(
        &state,
        NavigationEvent::PresentModal {
            route: TestRoute::Item("1".to_string()),
            presentation: aid_mvvm_router::ModalPresentation::Sheet,
        },
    )?;
    let replaced = aid_mvvm_router::reduce_navigation(
        &with_modal,
        NavigationEvent::ReplaceStack {
            routes: vec![TestRoute::Root, TestRoute::Item("3".to_string())],
        },
    )?;
    assert!(replaced.modals.is_empty());
    assert_eq!(replaced.active_route()?, &TestRoute::Item("3".to_string()));
    match &replaced.root {
        NavigationRoot::Tabs { tabs, .. } => {
            assert_eq!(tabs.len(), 2);
            assert_eq!(
                tabs[1].stack.routes,
                vec![TestRoute::Root, TestRoute::Section("9".to_string()),]
            );
        }
        _ => return Err("expected tabs root".into()),
    }
    Ok(())
}

#[test]
fn guarded_stack_denial_on_ancestor() -> Result<(), Box<dyn std::error::Error>> {
    let id = coordinator_id()?;
    let state = NavigationState::with_root(TestRoute::Root);
    let guard = DenyRouteGuard {
        denied: TestRoute::Category("42".to_string()),
    };
    let guards: &[&dyn NavigationGuard<TestRoute>] = &[&guard];
    match evaluate_stack_guards(
        &id,
        TestRoute::Item("42".to_string()),
        &state,
        guards,
        8,
        32,
    ) {
        Err(CoordinatorError::Guard {
            error: GuardError::Denied { .. },
        }) => {}
        _ => return Err("expected guard denial".into()),
    }
    assert_eq!(state.active_route()?, &TestRoute::Root);
    Ok(())
}

#[test]
fn guarded_stack_redirect_on_ancestor_and_destination() -> Result<(), Box<dyn std::error::Error>> {
    let id = coordinator_id()?;
    let state = NavigationState::with_root(TestRoute::Root);
    let ancestor_guard = RedirectRouteGuard {
        from: TestRoute::Section("42".to_string()),
        to: TestRoute::Section("7".to_string()),
    };
    let guards: &[&dyn NavigationGuard<TestRoute>] = &[&ancestor_guard];
    let stack = evaluate_stack_guards(
        &id,
        TestRoute::Item("42".to_string()),
        &state,
        guards,
        8,
        32,
    )?;
    assert_eq!(
        stack.routes,
        vec![TestRoute::Root, TestRoute::Section("7".to_string())]
    );
    let destination_guard = RedirectRouteGuard {
        from: TestRoute::Item("42".to_string()),
        to: TestRoute::Item("9".to_string()),
    };
    let guards: &[&dyn NavigationGuard<TestRoute>] = &[&destination_guard];
    let stack = evaluate_stack_guards(
        &id,
        TestRoute::Item("42".to_string()),
        &state,
        guards,
        8,
        32,
    )?;
    assert_eq!(
        stack.routes,
        vec![
            TestRoute::Root,
            TestRoute::Section("9".to_string()),
            TestRoute::Category("9".to_string()),
            TestRoute::Item("9".to_string()),
        ]
    );
    Ok(())
}

#[test]
fn guarded_stack_redirect_loop() -> Result<(), Box<dyn std::error::Error>> {
    let id = coordinator_id()?;
    let state = NavigationState::with_root(TestRoute::Root);
    let first = RedirectRouteGuard {
        from: TestRoute::Item("42".to_string()),
        to: TestRoute::Category("42".to_string()),
    };
    let second = RedirectRouteGuard {
        from: TestRoute::Category("42".to_string()),
        to: TestRoute::Item("42".to_string()),
    };
    let guards: &[&dyn NavigationGuard<TestRoute>] = &[&first, &second];
    match evaluate_stack_guards(
        &id,
        TestRoute::Item("42".to_string()),
        &state,
        guards,
        8,
        32,
    ) {
        Err(CoordinatorError::Guard {
            error: GuardError::RedirectLoop { .. },
        }) => {}
        _ => return Err("expected redirect loop".into()),
    }
    Ok(())
}

#[test]
fn coordinator_route_deep_link_stack_valid_and_back() -> Result<(), Box<dyn std::error::Error>> {
    let id = coordinator_id()?;
    let mut tree = CoordinatorTree::new(id.clone(), NavigationState::with_root(TestRoute::Root))?;
    let guards: &[&dyn NavigationGuard<TestRoute>] = &[];
    let (outcome, reconstructed) = tree.route_deep_link_stack(&id, "/item/42", guards)?;
    match outcome {
        CoordinatorOutcome::Handled { handled_by, .. } => assert_eq!(handled_by, id),
        _ => return Err("expected handled outcome".into()),
    }
    assert_eq!(reconstructed.entries.len(), 4);
    assert_eq!(
        tree.navigation().active_route()?,
        &TestRoute::Item("42".to_string())
    );
    let transition = tree.last_transition().ok_or("expected transition")?;
    assert_eq!(transition.kind, NavigationTransitionKind::DeepLink);
    assert_eq!(transition.transition, NavigationTransition::None);
    tree.apply_event(NavigationEvent::Back)?;
    let back_transition = tree.last_transition().ok_or("expected back transition")?;
    assert_eq!(back_transition.kind, NavigationTransitionKind::Pop);
    Ok(())
}

#[test]
fn coordinator_route_deep_link_stack_denied_and_redirected()
-> Result<(), Box<dyn std::error::Error>> {
    let id = coordinator_id()?;
    let mut tree = CoordinatorTree::new(id.clone(), NavigationState::with_root(TestRoute::Root))?;
    let guard = DenyRouteGuard {
        denied: TestRoute::Category("42".to_string()),
    };
    let guards: &[&dyn NavigationGuard<TestRoute>] = &[&guard];
    match tree.route_deep_link_stack(&id, "/item/42", guards) {
        Err(CoordinatorError::Guard {
            error: GuardError::Denied { .. },
        }) => {}
        _ => return Err("expected coordinator guard denial".into()),
    }
    assert_eq!(tree.navigation().active_route()?, &TestRoute::Root);
    let redirect = RedirectRouteGuard {
        from: TestRoute::Item("42".to_string()),
        to: TestRoute::Item("9".to_string()),
    };
    let guards: &[&dyn NavigationGuard<TestRoute>] = &[&redirect];
    let (_outcome, reconstructed) = tree.route_deep_link_stack(&id, "/item/42", guards)?;
    assert_eq!(
        reconstructed.destination().map(|entry| &entry.route),
        Some(&TestRoute::Item("9".to_string()))
    );
    assert_eq!(
        tree.navigation().active_route()?,
        &TestRoute::Item("9".to_string())
    );
    Ok(())
}

#[test]
fn assign_screen_ids_distinct_for_duplicate_routes() -> Result<(), Box<dyn std::error::Error>> {
    let mut next = 0u64;
    let reconstructed = assign_screen_ids(vec![TestRoute::Root, TestRoute::Root], &mut next)?;
    assert_eq!(reconstructed.entries.len(), 2);
    assert_eq!(reconstructed.entries[0].screen_id.value, "screen-1");
    assert_eq!(reconstructed.entries[1].screen_id.value, "screen-2");
    assert_ne!(
        reconstructed.entries[0].screen_id,
        reconstructed.entries[1].screen_id
    );
    Ok(())
}

#[test]
fn deep_link_schedules_priorities_and_prerequisites() -> Result<(), Box<dyn std::error::Error>> {
    let mut next = 0u64;
    let reconstructed = assign_screen_ids(
        vec![
            TestRoute::Root,
            TestRoute::Section("1".to_string()),
            TestRoute::Category("1".to_string()),
            TestRoute::Item("1".to_string()),
        ],
        &mut next,
    )?;
    let destination_effect_ids = vec![
        EffectId {
            value: "effect-1".to_string(),
        },
        EffectId {
            value: "effect-2".to_string(),
        },
    ];
    let schedules = reconstructed.deep_link_schedules(&destination_effect_ids);
    assert_eq!(schedules.len(), 4);
    assert_eq!(schedules[0].0, reconstructed.entries[3].screen_id);
    assert_eq!(schedules[0].1.priority, EffectPriority::High);
    assert!(schedules[0].1.prerequisite_effect_ids.is_empty());
    assert_eq!(schedules[1].0, reconstructed.entries[2].screen_id);
    assert_eq!(schedules[2].0, reconstructed.entries[1].screen_id);
    assert_eq!(schedules[3].0, reconstructed.entries[0].screen_id);
    for schedule in &schedules[1..] {
        assert_eq!(schedule.1.priority, EffectPriority::Background);
        assert_eq!(schedule.1.prerequisite_effect_ids, destination_effect_ids);
    }
    Ok(())
}
