use aid_mvvm_router::{
    ModalEntry, ModalPresentation, NavigationEvent, NavigationRoot, NavigationStack,
    NavigationState, Route, RouteParam, RouterError, RouterReducer, SerializedRoute, TabId,
    reduce_navigation,
};

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
enum Screen {
    Home,
    Detail,
    Settings,
    ModalRoot,
    ModalDetail,
    ModalThird,
    Nested,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
enum DummyRoute {
    Home,
}

impl Route for DummyRoute {
    fn to_serialized(&self) -> SerializedRoute {
        SerializedRoute {
            path: "/home".to_string(),
            params: Vec::new(),
        }
    }

    fn from_serialized(_serialized: &SerializedRoute) -> Result<Self, RouterError> {
        Ok(Self::Home)
    }
}

fn apply<R: Clone>(
    state: NavigationState<R>,
    events: Vec<NavigationEvent<R>>,
) -> Result<NavigationState<R>, RouterError> {
    let mut current = state;
    for event in events {
        current = reduce_navigation(&current, event)?;
    }
    Ok(current)
}

fn assert_router_error<T>(
    actual: Result<T, RouterError>,
    expected: RouterError,
) -> Result<(), Box<dyn std::error::Error>> {
    match actual {
        Err(actual_error) => {
            assert_eq!(actual_error, expected);
            Ok(())
        }
        Ok(_) => Err(format!("expected error {expected:?}").into()),
    }
}

fn root_routes(state: &NavigationState<Screen>) -> Result<Vec<Screen>, Box<dyn std::error::Error>> {
    match &state.root {
        NavigationRoot::Stack { stack } => Ok(stack.routes().to_vec()),
        NavigationRoot::Tabs { .. } => Err("expected single stack".into()),
    }
}

fn tab_routes(
    state: &NavigationState<Screen>,
    tab_id: &str,
) -> Result<Vec<Screen>, Box<dyn std::error::Error>> {
    let Some(tabs) = state.tabs() else {
        return Err("expected tabbed navigation".into());
    };
    let Some(tab) = tabs.iter().find(|tab| tab.id.as_str() == tab_id) else {
        return Err(format!("tab {tab_id} not found").into());
    };
    Ok(tab.stack.routes().to_vec())
}

fn modal_routes(
    state: &NavigationState<Screen>,
) -> Result<Vec<Screen>, Box<dyn std::error::Error>> {
    Ok(state
        .top_modal()
        .ok_or("expected top modal")?
        .stack
        .routes()
        .to_vec())
}

fn tabbed_state() -> Result<NavigationState<Screen>, RouterError> {
    NavigationState::with_tabs(
        vec![
            (TabId::new("home")?, Screen::Home),
            (TabId::new("feed")?, Screen::Detail),
            (TabId::new("settings")?, Screen::Settings),
        ],
        TabId::new("home")?,
    )
}

#[test]
fn modal_operations_act_on_top_modal_only() -> Result<(), Box<dyn std::error::Error>> {
    let state = apply(
        NavigationState::with_root(Screen::Home),
        vec![
            NavigationEvent::Push {
                route: Screen::Detail,
            },
            NavigationEvent::PresentModal {
                route: Screen::ModalRoot,
                presentation: ModalPresentation::Sheet,
            },
            NavigationEvent::Push {
                route: Screen::ModalDetail,
            },
            NavigationEvent::Push {
                route: Screen::ModalThird,
            },
            NavigationEvent::Pop,
            NavigationEvent::Replace {
                route: Screen::Nested,
            },
            NavigationEvent::PopToRoot,
        ],
    )?;
    assert_eq!(root_routes(&state)?, vec![Screen::Home, Screen::Detail]);
    assert_eq!(modal_routes(&state)?, vec![Screen::ModalRoot]);
    assert_eq!(state.active_route()?, &Screen::ModalRoot);
    Ok(())
}

#[test]
fn nested_modals_only_topmost_changes_and_dismiss_restores()
-> Result<(), Box<dyn std::error::Error>> {
    let state = apply(
        NavigationState::with_root(Screen::Home),
        vec![
            NavigationEvent::PresentModal {
                route: Screen::ModalRoot,
                presentation: ModalPresentation::Sheet,
            },
            NavigationEvent::Push {
                route: Screen::ModalDetail,
            },
            NavigationEvent::PresentModal {
                route: Screen::Nested,
                presentation: ModalPresentation::Sheet,
            },
            NavigationEvent::Push {
                route: Screen::ModalThird,
            },
        ],
    )?;
    assert_eq!(state.modals.len(), 2);
    assert_eq!(state.modals[0].stack.top()?, &Screen::ModalDetail);
    assert_eq!(
        state.top_modal().ok_or("expected top modal")?.stack.top()?,
        &Screen::ModalThird
    );
    let dismissed = reduce_navigation(&state, NavigationEvent::DismissModal)?;
    assert_eq!(dismissed.modals.len(), 1);
    assert_eq!(dismissed.active_route()?, &Screen::ModalDetail);
    Ok(())
}

#[test]
fn back_pops_inside_modal_then_dismisses_then_pops_underlying()
-> Result<(), Box<dyn std::error::Error>> {
    let mut state = apply(
        NavigationState::with_root(Screen::Home),
        vec![
            NavigationEvent::Push {
                route: Screen::Detail,
            },
            NavigationEvent::PresentModal {
                route: Screen::ModalRoot,
                presentation: ModalPresentation::Sheet,
            },
            NavigationEvent::Push {
                route: Screen::ModalDetail,
            },
            NavigationEvent::Push {
                route: Screen::ModalThird,
            },
        ],
    )?;
    state = reduce_navigation(&state, NavigationEvent::Back)?;
    assert_eq!(
        modal_routes(&state)?,
        vec![Screen::ModalRoot, Screen::ModalDetail]
    );
    state = reduce_navigation(&state, NavigationEvent::Back)?;
    assert_eq!(modal_routes(&state)?, vec![Screen::ModalRoot]);
    state = reduce_navigation(&state, NavigationEvent::Back)?;
    assert!(state.modals.is_empty());
    assert_eq!(root_routes(&state)?, vec![Screen::Home, Screen::Detail]);
    state = reduce_navigation(&state, NavigationEvent::Back)?;
    assert_eq!(root_routes(&state)?, vec![Screen::Home]);
    Ok(())
}

#[test]
fn pop_at_modal_root_returns_cannot_pop_root() -> Result<(), Box<dyn std::error::Error>> {
    let state = apply(
        NavigationState::with_root(Screen::Home),
        vec![NavigationEvent::PresentModal {
            route: Screen::ModalRoot,
            presentation: ModalPresentation::Sheet,
        }],
    )?;
    assert_router_error(
        reduce_navigation(&state, NavigationEvent::Pop),
        RouterError::CannotPopRoot,
    )
}

#[test]
fn empty_modal_stack_fails_validate_and_reduce() -> Result<(), Box<dyn std::error::Error>> {
    let mut state = NavigationState::with_root(Screen::Home);
    state.modals.push(ModalEntry {
        stack: NavigationStack { routes: Vec::new() },
        presentation: ModalPresentation::Sheet,
    });
    assert_router_error(state.validate(), RouterError::EmptyStack)?;
    assert_router_error(
        reduce_navigation(
            &state,
            NavigationEvent::Push {
                route: Screen::Detail,
            },
        ),
        RouterError::EmptyStack,
    )?;

    let mut nested = apply(
        NavigationState::with_root(Screen::Home),
        vec![
            NavigationEvent::PresentModal {
                route: Screen::ModalRoot,
                presentation: ModalPresentation::Sheet,
            },
            NavigationEvent::PresentModal {
                route: Screen::Nested,
                presentation: ModalPresentation::Sheet,
            },
        ],
    )?;
    nested.modals[0].stack = NavigationStack { routes: Vec::new() };
    assert_router_error(nested.validate(), RouterError::EmptyStack)?;
    assert_router_error(
        reduce_navigation(&nested, NavigationEvent::Back),
        RouterError::EmptyStack,
    )
}

#[test]
fn reset_in_tabbed_clears_modals_and_only_active_tab() -> Result<(), Box<dyn std::error::Error>> {
    let state = apply(
        tabbed_state()?,
        vec![
            NavigationEvent::SwitchTab {
                tab_id: TabId::new("feed")?,
            },
            NavigationEvent::Push {
                route: Screen::Detail,
            },
            NavigationEvent::PresentModal {
                route: Screen::ModalRoot,
                presentation: ModalPresentation::Sheet,
            },
        ],
    )?;
    let reset = reduce_navigation(
        &state,
        NavigationEvent::Reset {
            root: Screen::Nested,
        },
    )?;
    assert!(reset.modals.is_empty());
    assert_eq!(reset.active_tab().map(|id| id.as_str()), Some("feed"));
    assert_eq!(tab_routes(&reset, "feed")?, vec![Screen::Nested]);
    assert_eq!(tab_routes(&reset, "home")?, vec![Screen::Home]);
    assert_eq!(reset.active_route()?, &Screen::Nested);
    Ok(())
}

#[test]
fn switch_tab_clears_modals_and_unknown_tab_errors() -> Result<(), Box<dyn std::error::Error>> {
    let with_modal = apply(
        tabbed_state()?,
        vec![NavigationEvent::PresentModal {
            route: Screen::ModalRoot,
            presentation: ModalPresentation::Sheet,
        }],
    )?;
    let switched = reduce_navigation(
        &with_modal,
        NavigationEvent::SwitchTab {
            tab_id: TabId::new("feed")?,
        },
    )?;
    assert!(switched.modals.is_empty());
    assert_eq!(switched.active_route()?, &Screen::Detail);

    let with_modal_again = apply(
        switched,
        vec![NavigationEvent::PresentModal {
            route: Screen::ModalRoot,
            presentation: ModalPresentation::Sheet,
        }],
    )?;
    let same = reduce_navigation(
        &with_modal_again,
        NavigationEvent::SwitchTab {
            tab_id: TabId::new("feed")?,
        },
    )?;
    assert!(same.modals.is_empty());
    assert_eq!(same.active_route()?, &Screen::Detail);

    let with_modal = apply(
        tabbed_state()?,
        vec![NavigationEvent::PresentModal {
            route: Screen::ModalRoot,
            presentation: ModalPresentation::Sheet,
        }],
    )?;
    assert_router_error(
        reduce_navigation(
            &with_modal,
            NavigationEvent::SwitchTab {
                tab_id: TabId::new("missing")?,
            },
        ),
        RouterError::UnknownTab {
            tab_id: "missing".to_string(),
        },
    )
}

#[test]
fn pop_to_depth_on_root_stack() -> Result<(), Box<dyn std::error::Error>> {
    let state = apply(
        NavigationState::with_root(Screen::Home),
        vec![
            NavigationEvent::Push {
                route: Screen::Detail,
            },
            NavigationEvent::Push {
                route: Screen::Settings,
            },
            NavigationEvent::Push {
                route: Screen::Nested,
            },
        ],
    )?;
    let truncated = reduce_navigation(&state, NavigationEvent::PopToDepth { depth: 2 })?;
    assert_eq!(root_routes(&truncated)?, vec![Screen::Home, Screen::Detail]);
    let root_only = reduce_navigation(&truncated, NavigationEvent::PopToDepth { depth: 1 })?;
    assert_eq!(root_routes(&root_only)?, vec![Screen::Home]);
    let equal = reduce_navigation(&root_only, NavigationEvent::PopToDepth { depth: 1 })?;
    assert_eq!(root_routes(&equal)?, vec![Screen::Home]);
    assert_router_error(
        reduce_navigation(&root_only, NavigationEvent::PopToDepth { depth: 0 }),
        RouterError::InvalidDepth {
            depth: 0,
            current_depth: 1,
        },
    )?;
    assert_router_error(
        reduce_navigation(&root_only, NavigationEvent::PopToDepth { depth: 2 }),
        RouterError::InvalidDepth {
            depth: 2,
            current_depth: 1,
        },
    )
}

#[test]
fn pop_to_depth_on_modal_stack() -> Result<(), Box<dyn std::error::Error>> {
    let state = apply(
        NavigationState::with_root(Screen::Home),
        vec![
            NavigationEvent::PresentModal {
                route: Screen::ModalRoot,
                presentation: ModalPresentation::Sheet,
            },
            NavigationEvent::Push {
                route: Screen::ModalDetail,
            },
            NavigationEvent::Push {
                route: Screen::ModalThird,
            },
        ],
    )?;
    let truncated = reduce_navigation(&state, NavigationEvent::PopToDepth { depth: 2 })?;
    assert_eq!(
        modal_routes(&truncated)?,
        vec![Screen::ModalRoot, Screen::ModalDetail]
    );
    let root_only = reduce_navigation(&truncated, NavigationEvent::PopToDepth { depth: 1 })?;
    assert_eq!(modal_routes(&root_only)?, vec![Screen::ModalRoot]);
    let equal = reduce_navigation(&root_only, NavigationEvent::PopToDepth { depth: 1 })?;
    assert_eq!(modal_routes(&equal)?, vec![Screen::ModalRoot]);
    assert_router_error(
        reduce_navigation(&root_only, NavigationEvent::PopToDepth { depth: 0 }),
        RouterError::InvalidDepth {
            depth: 0,
            current_depth: 1,
        },
    )?;
    assert_router_error(
        reduce_navigation(&root_only, NavigationEvent::PopToDepth { depth: 4 }),
        RouterError::InvalidDepth {
            depth: 4,
            current_depth: 1,
        },
    )
}

#[test]
fn pop_to_depth_json_serialization() -> Result<(), Box<dyn std::error::Error>> {
    let event = NavigationEvent::<Screen>::PopToDepth { depth: 2 };
    assert_eq!(
        serde_json::to_string(&event)?,
        r#"{"kind":"pop_to_depth","depth":2}"#
    );
    Ok(())
}

#[test]
fn serialized_route_tabbed_modal_round_trip() -> Result<(), Box<dyn std::error::Error>> {
    let state = apply(
        NavigationState::with_tabs(
            vec![
                (TabId::new("home")?, SerializedRoute::from_path("/home")?),
                (TabId::new("feed")?, SerializedRoute::from_path("/feed")?),
            ],
            TabId::new("home")?,
        )?,
        vec![
            NavigationEvent::PresentModal {
                route: SerializedRoute::from_path("/modal-root")?,
                presentation: ModalPresentation::Sheet,
            },
            NavigationEvent::Push {
                route: SerializedRoute::from_path("/modal-detail")?,
            },
            NavigationEvent::PresentModal {
                route: SerializedRoute::from_path("/nested")?,
                presentation: ModalPresentation::Sheet,
            },
            NavigationEvent::Push {
                route: SerializedRoute::from_path("/nested-detail")?,
            },
        ],
    )?;
    let restored = state.to_serialized().to_typed::<SerializedRoute>()?;
    assert_eq!(restored, state);
    Ok(())
}

#[test]
fn to_typed_validates_before_from_serialized() -> Result<(), Box<dyn std::error::Error>> {
    let root = NavigationState::with_root(SerializedRoute {
        path: String::new(),
        params: Vec::new(),
    });
    assert_router_error(
        root.to_typed::<DummyRoute>(),
        RouterError::InvalidRoutePath {
            path: String::new(),
        },
    )?;

    let tab = NavigationState::with_tabs(
        vec![(
            TabId::new("home")?,
            SerializedRoute {
                path: "home".to_string(),
                params: Vec::new(),
            },
        )],
        TabId::new("home")?,
    )?;
    assert_router_error(
        tab.to_typed::<DummyRoute>(),
        RouterError::InvalidRoutePath {
            path: "home".to_string(),
        },
    )?;

    let mut modal = NavigationState::with_root(SerializedRoute::from_path("/home")?);
    modal.modals.push(ModalEntry {
        stack: NavigationStack::new(SerializedRoute {
            path: "/home".to_string(),
            params: vec![RouteParam {
                key: " ".to_string(),
                value: "x".to_string(),
            }],
        }),
        presentation: ModalPresentation::Sheet,
    });
    assert_router_error(
        modal.to_typed::<DummyRoute>(),
        RouterError::EmptyRouteParamKey,
    )
}

#[test]
fn router_reducer_default_compiles() -> Result<(), Box<dyn std::error::Error>> {
    assert_eq!(
        RouterReducer::<Screen>::default(),
        RouterReducer::<Screen>::new()
    );
    Ok(())
}
