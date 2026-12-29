use std::sync::{Arc, Mutex};

use aid_mvvm_core::testing::{
    GoldenInput, GoldenReplayError, parse_golden_sequence, record_golden_sequence,
    replay_golden_sequence, serialize_golden_sequence, verify_reducer_error,
    verify_reducer_transition,
};
use aid_mvvm_core::{Observer, Snapshot, Store, StoreError};
use aid_mvvm_router::{
    ModalEntry, ModalPresentation, NavigationEvent, NavigationRoot, NavigationStack,
    NavigationState, Route, RouteParam, RouterEffect, RouterError, RouterReducer, SerializedRoute,
    TabId, reduce_navigation,
};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
enum AppRoute {
    Home,
    Feed,
    ItemDetail { id: String, section: Option<String> },
    Settings,
    Compose { draft_id: String },
}

impl Route for AppRoute {
    fn to_serialized(&self) -> SerializedRoute {
        match self {
            Self::Home => SerializedRoute {
                path: "/home".to_string(),
                params: Vec::new(),
            },
            Self::Feed => SerializedRoute {
                path: "/feed".to_string(),
                params: Vec::new(),
            },
            Self::Settings => SerializedRoute {
                path: "/settings".to_string(),
                params: Vec::new(),
            },
            Self::ItemDetail { id, section } => {
                let mut params = vec![RouteParam {
                    key: "id".to_string(),
                    value: id.clone(),
                }];
                if let Some(section) = section {
                    params.push(RouteParam {
                        key: "section".to_string(),
                        value: section.clone(),
                    });
                }
                SerializedRoute {
                    path: "/items".to_string(),
                    params,
                }
            }
            Self::Compose { draft_id } => SerializedRoute {
                path: "/compose".to_string(),
                params: vec![RouteParam {
                    key: "draft_id".to_string(),
                    value: draft_id.clone(),
                }],
            },
        }
    }

    fn from_serialized(serialized: &SerializedRoute) -> Result<Self, RouterError> {
        serialized.validate()?;
        match serialized.path.as_str() {
            "/home" => Ok(Self::Home),
            "/feed" => Ok(Self::Feed),
            "/settings" => Ok(Self::Settings),
            "/items" => {
                let Some(id) = serialized.param("id") else {
                    return Err(RouterError::RouteDeserializationFailed {
                        message: "missing 'id' param for ItemDetail".to_string(),
                    });
                };
                if id.trim().is_empty() {
                    return Err(RouterError::RouteDeserializationFailed {
                        message: "empty 'id' param for ItemDetail".to_string(),
                    });
                }
                Ok(Self::ItemDetail {
                    id: id.to_string(),
                    section: serialized.param("section").map(|value| value.to_string()),
                })
            }
            "/compose" => {
                let Some(draft_id) = serialized.param("draft_id") else {
                    return Err(RouterError::RouteDeserializationFailed {
                        message: "missing 'draft_id' param for Compose".to_string(),
                    });
                };
                if draft_id.trim().is_empty() {
                    return Err(RouterError::RouteDeserializationFailed {
                        message: "empty 'draft_id' param for Compose".to_string(),
                    });
                }
                Ok(Self::Compose {
                    draft_id: draft_id.to_string(),
                })
            }
            _ => Err(RouterError::RouteDeserializationFailed {
                message: format!("unknown route path: {}", serialized.path),
            }),
        }
    }
}

fn home_state() -> NavigationState<AppRoute> {
    NavigationState::with_root(AppRoute::Home)
}

fn stack_state(
    routes: Vec<AppRoute>,
    modals: Vec<ModalEntry<AppRoute>>,
) -> NavigationState<AppRoute> {
    NavigationState {
        root: NavigationRoot::Stack {
            stack: NavigationStack { routes },
        },
        modals,
    }
}

fn tabbed_state() -> Result<NavigationState<AppRoute>, Box<dyn std::error::Error>> {
    let home_id = TabId::new("home")?;
    let feed_id = TabId::new("feed")?;
    let settings_id = TabId::new("settings")?;
    Ok(NavigationState::with_tabs(
        vec![
            (home_id.clone(), AppRoute::Home),
            (feed_id, AppRoute::Feed),
            (settings_id, AppRoute::Settings),
        ],
        home_id,
    )?)
}

fn tab_routes(
    state: &NavigationState<AppRoute>,
    tab_id: &str,
) -> Result<Vec<AppRoute>, Box<dyn std::error::Error>> {
    let Some(tabs) = state.tabs() else {
        return Err("expected tabbed navigation".into());
    };
    let Some(tab) = tabs.iter().find(|tab| tab.id.as_str() == tab_id) else {
        return Err(format!("tab {tab_id} not found").into());
    };
    Ok(tab.stack.routes().to_vec())
}

fn assert_router_error(
    actual: Result<NavigationState<AppRoute>, RouterError>,
    expected: RouterError,
) -> Result<(), Box<dyn std::error::Error>> {
    match actual {
        Err(actual_error) => {
            assert_eq!(actual_error, expected);
            Ok(())
        }
        Ok(state) => Err(format!("expected error {expected:?}, but got state {state:?}").into()),
    }
}

fn assert_route_error(
    actual: Result<AppRoute, RouterError>,
    expected: RouterError,
) -> Result<(), Box<dyn std::error::Error>> {
    match actual {
        Err(actual_error) => {
            assert_eq!(actual_error, expected);
            Ok(())
        }
        Ok(route) => Err(format!("expected error {expected:?}, but got route {route:?}").into()),
    }
}

fn golden_next_navigation(
    _current: &NavigationState<AppRoute>,
    state: &NavigationState<AppRoute>,
    _effects: &[RouterEffect],
) -> NavigationState<AppRoute> {
    state.clone()
}

#[derive(Clone, Default)]
struct RecordingObserver {
    snapshots: Arc<Mutex<Vec<Snapshot<NavigationState<AppRoute>>>>>,
}

impl Observer<NavigationState<AppRoute>> for RecordingObserver {
    fn on_snapshot(&self, snapshot: &Snapshot<NavigationState<AppRoute>>) {
        if let Ok(mut guard) = self.snapshots.lock() {
            guard.push(snapshot.clone());
        }
    }
}

#[test]
fn route_round_trip_home_feed_and_settings() -> Result<(), Box<dyn std::error::Error>> {
    for route in [AppRoute::Home, AppRoute::Feed, AppRoute::Settings] {
        let serialized = route.to_serialized();
        let restored = AppRoute::from_serialized(&serialized)?;
        assert_eq!(restored, route);
    }
    Ok(())
}

#[test]
fn route_round_trip_item_detail_with_section() -> Result<(), Box<dyn std::error::Error>> {
    let route = AppRoute::ItemDetail {
        id: "42".to_string(),
        section: Some("news".to_string()),
    };
    let serialized = route.to_serialized();
    assert_eq!(serialized.path, "/items");
    assert_eq!(serialized.param("id"), Some("42"));
    assert_eq!(serialized.param("section"), Some("news"));
    let restored = AppRoute::from_serialized(&serialized)?;
    assert_eq!(restored, route);
    Ok(())
}

#[test]
fn route_round_trip_item_detail_without_section() -> Result<(), Box<dyn std::error::Error>> {
    let route = AppRoute::ItemDetail {
        id: "7".to_string(),
        section: None,
    };
    let serialized = route.to_serialized();
    assert_eq!(serialized.param("id"), Some("7"));
    assert_eq!(serialized.param("section"), None);
    let restored = AppRoute::from_serialized(&serialized)?;
    assert_eq!(restored, route);
    Ok(())
}

#[test]
fn route_round_trip_compose() -> Result<(), Box<dyn std::error::Error>> {
    let route = AppRoute::Compose {
        draft_id: "draft-1".to_string(),
    };
    let serialized = route.to_serialized();
    assert_eq!(serialized.path, "/compose");
    assert_eq!(serialized.param("draft_id"), Some("draft-1"));
    let restored = AppRoute::from_serialized(&serialized)?;
    assert_eq!(restored, route);
    Ok(())
}

#[test]
fn serialized_route_json_round_trip() -> Result<(), Box<dyn std::error::Error>> {
    let routes = [
        AppRoute::Home,
        AppRoute::Feed,
        AppRoute::Settings,
        AppRoute::ItemDetail {
            id: "42".to_string(),
            section: Some("news".to_string()),
        },
        AppRoute::Compose {
            draft_id: "draft-9".to_string(),
        },
    ];
    for route in routes {
        let serialized = route.to_serialized();
        let json = serde_json::to_string(&serialized)?;
        let restored: SerializedRoute = serde_json::from_str(&json)?;
        assert_eq!(restored, serialized);
        assert_eq!(AppRoute::from_serialized(&restored)?, route);
    }
    Ok(())
}

#[test]
fn navigation_state_json_round_trip_single_stack() -> Result<(), Box<dyn std::error::Error>> {
    let state = stack_state(
        vec![
            AppRoute::Home,
            AppRoute::Feed,
            AppRoute::ItemDetail {
                id: "42".to_string(),
                section: Some("news".to_string()),
            },
        ],
        vec![ModalEntry::new(
            AppRoute::Settings,
            ModalPresentation::Sheet,
        )],
    );
    let json = serde_json::to_string(&state)?;
    let restored: NavigationState<AppRoute> = serde_json::from_str(&json)?;
    assert_eq!(restored, state);
    Ok(())
}

#[test]
fn navigation_state_json_round_trip_tabbed_with_modals() -> Result<(), Box<dyn std::error::Error>> {
    let initial = tabbed_state()?;
    let with_modal = reduce_navigation(
        &initial,
        NavigationEvent::PresentModal {
            route: AppRoute::Compose {
                draft_id: "draft-1".to_string(),
            },
            presentation: ModalPresentation::FullScreen,
        },
    )?;
    let json = serde_json::to_string(&with_modal)?;
    let restored: NavigationState<AppRoute> = serde_json::from_str(&json)?;
    assert_eq!(restored, with_modal);
    Ok(())
}

#[test]
fn navigation_state_into_typed_round_trip() -> Result<(), Box<dyn std::error::Error>> {
    let initial = tabbed_state()?;
    let with_modal = reduce_navigation(
        &initial,
        NavigationEvent::PresentModal {
            route: AppRoute::Settings,
            presentation: ModalPresentation::Sheet,
        },
    )?;
    let serialized_state = with_modal.to_serialized();
    let restored = serialized_state.into_typed::<AppRoute>()?;
    assert_eq!(restored, with_modal);

    let json = serde_json::to_string(&serialized_state)?;
    let parsed: NavigationState<SerializedRoute> = serde_json::from_str(&json)?;
    assert_eq!(parsed, serialized_state);
    assert_eq!(parsed.into_typed::<AppRoute>()?, with_modal);
    Ok(())
}

#[test]
fn invalid_route_path_empty_returns_error() -> Result<(), Box<dyn std::error::Error>> {
    let serialized = SerializedRoute {
        path: String::new(),
        params: Vec::new(),
    };
    assert_route_error(
        AppRoute::from_serialized(&serialized),
        RouterError::InvalidRoutePath {
            path: String::new(),
        },
    )
}

#[test]
fn invalid_route_path_missing_leading_slash_returns_error() -> Result<(), Box<dyn std::error::Error>>
{
    let serialized = SerializedRoute {
        path: "home".to_string(),
        params: Vec::new(),
    };
    assert_route_error(
        AppRoute::from_serialized(&serialized),
        RouterError::InvalidRoutePath {
            path: "home".to_string(),
        },
    )
}

#[test]
fn serialized_route_new_rejects_invalid_paths() -> Result<(), Box<dyn std::error::Error>> {
    match SerializedRoute::new("", Vec::new()) {
        Err(RouterError::InvalidRoutePath { path }) => {
            assert_eq!(path, String::new());
        }
        Err(other) => return Err(format!("unexpected error: {other:?}").into()),
        Ok(_) => return Err("expected invalid path error for empty path".into()),
    }
    match SerializedRoute::new("home", Vec::new()) {
        Err(RouterError::InvalidRoutePath { path }) => {
            assert_eq!(path, "home");
        }
        Err(other) => return Err(format!("unexpected error: {other:?}").into()),
        Ok(_) => return Err("expected invalid path error for missing slash".into()),
    }
    Ok(())
}

#[test]
fn empty_route_param_key_returns_error() -> Result<(), Box<dyn std::error::Error>> {
    match RouteParam::new("", "value") {
        Err(RouterError::EmptyRouteParamKey) => {}
        Err(other) => return Err(format!("unexpected error: {other:?}").into()),
        Ok(_) => return Err("expected empty param key error".into()),
    }
    match RouteParam::new("   ", "value") {
        Err(RouterError::EmptyRouteParamKey) => {}
        Err(other) => return Err(format!("unexpected error: {other:?}").into()),
        Ok(_) => return Err("expected empty param key error for whitespace".into()),
    }
    match SerializedRoute::new(
        "/home",
        vec![RouteParam {
            key: " ".to_string(),
            value: "x".to_string(),
        }],
    ) {
        Err(RouterError::EmptyRouteParamKey) => {}
        Err(other) => return Err(format!("unexpected error: {other:?}").into()),
        Ok(_) => return Err("expected empty param key error from SerializedRoute".into()),
    }
    Ok(())
}

#[test]
fn unknown_serialized_route_returns_error() -> Result<(), Box<dyn std::error::Error>> {
    let serialized = SerializedRoute {
        path: "/unknown".to_string(),
        params: Vec::new(),
    };
    match AppRoute::from_serialized(&serialized) {
        Err(RouterError::RouteDeserializationFailed { message }) => {
            assert!(message.contains("/unknown"));
        }
        Err(other) => return Err(format!("unexpected error: {other:?}").into()),
        Ok(route) => return Err(format!("expected unknown route error, got {route:?}").into()),
    }
    Ok(())
}

#[test]
fn malformed_item_detail_missing_id_returns_error() -> Result<(), Box<dyn std::error::Error>> {
    let serialized = SerializedRoute {
        path: "/items".to_string(),
        params: Vec::new(),
    };
    match AppRoute::from_serialized(&serialized) {
        Err(RouterError::RouteDeserializationFailed { .. }) => Ok(()),
        Err(other) => Err(format!("unexpected error: {other:?}").into()),
        Ok(route) => Err(format!("expected malformed route error, got {route:?}").into()),
    }
}

#[test]
fn malformed_compose_missing_draft_id_returns_error() -> Result<(), Box<dyn std::error::Error>> {
    let serialized = SerializedRoute {
        path: "/compose".to_string(),
        params: Vec::new(),
    };
    match AppRoute::from_serialized(&serialized) {
        Err(RouterError::RouteDeserializationFailed { .. }) => Ok(()),
        Err(other) => Err(format!("unexpected error: {other:?}").into()),
        Ok(route) => Err(format!("expected malformed route error, got {route:?}").into()),
    }
}

#[test]
fn push_and_pop_single_stack() -> Result<(), Box<dyn std::error::Error>> {
    let pushed = reduce_navigation(
        &home_state(),
        NavigationEvent::Push {
            route: AppRoute::Feed,
        },
    )?;
    assert_eq!(
        pushed,
        stack_state(vec![AppRoute::Home, AppRoute::Feed], Vec::new())
    );
    let pushed_again = reduce_navigation(
        &pushed,
        NavigationEvent::Push {
            route: AppRoute::ItemDetail {
                id: "42".to_string(),
                section: None,
            },
        },
    )?;
    assert_eq!(
        pushed_again.active_stack_top()?,
        &AppRoute::ItemDetail {
            id: "42".to_string(),
            section: None,
        }
    );
    let popped = reduce_navigation(&pushed_again, NavigationEvent::Pop)?;
    assert_eq!(popped, pushed);
    Ok(())
}

#[test]
fn back_pops_when_no_modal() -> Result<(), Box<dyn std::error::Error>> {
    let initial = stack_state(vec![AppRoute::Home, AppRoute::Feed], Vec::new());
    let next = reduce_navigation(&initial, NavigationEvent::Back)?;
    assert_eq!(next, home_state());
    Ok(())
}

#[test]
fn back_at_root_returns_cannot_pop_root_and_keeps_root() -> Result<(), Box<dyn std::error::Error>> {
    assert_router_error(
        reduce_navigation(&home_state(), NavigationEvent::Back),
        RouterError::CannotPopRoot,
    )
}

#[test]
fn pop_at_root_returns_cannot_pop_root() -> Result<(), Box<dyn std::error::Error>> {
    assert_router_error(
        reduce_navigation(&home_state(), NavigationEvent::Pop),
        RouterError::CannotPopRoot,
    )
}

#[test]
fn pop_to_root_from_deep_stack() -> Result<(), Box<dyn std::error::Error>> {
    let initial = stack_state(
        vec![
            AppRoute::Home,
            AppRoute::Feed,
            AppRoute::Settings,
            AppRoute::Compose {
                draft_id: "draft-1".to_string(),
            },
        ],
        Vec::new(),
    );
    let next = reduce_navigation(&initial, NavigationEvent::PopToRoot)?;
    assert_eq!(next, home_state());
    Ok(())
}

#[test]
fn replace_top_route() -> Result<(), Box<dyn std::error::Error>> {
    let initial = stack_state(vec![AppRoute::Home, AppRoute::Feed], Vec::new());
    let next = reduce_navigation(
        &initial,
        NavigationEvent::Replace {
            route: AppRoute::Settings,
        },
    )?;
    assert_eq!(
        next,
        stack_state(vec![AppRoute::Home, AppRoute::Settings], Vec::new())
    );
    let at_root = reduce_navigation(
        &home_state(),
        NavigationEvent::Replace {
            route: AppRoute::Feed,
        },
    )?;
    assert_eq!(at_root, stack_state(vec![AppRoute::Feed], Vec::new()));
    Ok(())
}

#[test]
fn reset_clears_stack_and_modals() -> Result<(), Box<dyn std::error::Error>> {
    let initial = stack_state(
        vec![AppRoute::Home, AppRoute::Feed],
        vec![ModalEntry::new(
            AppRoute::Settings,
            ModalPresentation::Sheet,
        )],
    );
    let next = reduce_navigation(
        &initial,
        NavigationEvent::Reset {
            root: AppRoute::Compose {
                draft_id: "draft-2".to_string(),
            },
        },
    )?;
    assert_eq!(
        next,
        stack_state(
            vec![AppRoute::Compose {
                draft_id: "draft-2".to_string()
            }],
            Vec::new()
        )
    );
    Ok(())
}

#[test]
fn present_modal_sheet_and_full_screen() -> Result<(), Box<dyn std::error::Error>> {
    let sheet = reduce_navigation(
        &home_state(),
        NavigationEvent::PresentModal {
            route: AppRoute::Settings,
            presentation: ModalPresentation::Sheet,
        },
    )?;
    assert_eq!(
        sheet,
        stack_state(
            vec![AppRoute::Home],
            vec![ModalEntry::new(
                AppRoute::Settings,
                ModalPresentation::Sheet
            )]
        )
    );
    assert_eq!(sheet.active_route()?, &AppRoute::Settings);

    let full = reduce_navigation(
        &home_state(),
        NavigationEvent::PresentModal {
            route: AppRoute::Settings,
            presentation: ModalPresentation::FullScreen,
        },
    )?;
    assert_eq!(
        full,
        stack_state(
            vec![AppRoute::Home],
            vec![ModalEntry::new(
                AppRoute::Settings,
                ModalPresentation::FullScreen
            )]
        )
    );
    Ok(())
}

#[test]
fn present_modal_defaults_to_sheet_from_json() -> Result<(), Box<dyn std::error::Error>> {
    let event: NavigationEvent<AppRoute> =
        serde_json::from_str(r#"{"kind":"present_modal","route":"Settings"}"#)?;
    match event {
        NavigationEvent::PresentModal {
            route,
            presentation,
        } => {
            assert_eq!(route, AppRoute::Settings);
            assert_eq!(presentation, ModalPresentation::Sheet);
        }
        other => return Err(format!("expected present_modal event, got {other:?}").into()),
    }
    Ok(())
}

#[test]
fn multiple_stacked_modals_and_dismiss_modal() -> Result<(), Box<dyn std::error::Error>> {
    let first = reduce_navigation(
        &home_state(),
        NavigationEvent::PresentModal {
            route: AppRoute::Settings,
            presentation: ModalPresentation::Sheet,
        },
    )?;
    let second = reduce_navigation(
        &first,
        NavigationEvent::PresentModal {
            route: AppRoute::Compose {
                draft_id: "draft-1".to_string(),
            },
            presentation: ModalPresentation::FullScreen,
        },
    )?;
    assert_eq!(second.modals().len(), 2);
    assert_eq!(
        second.top_modal().map(|modal| &modal.route),
        Some(&AppRoute::Compose {
            draft_id: "draft-1".to_string()
        })
    );
    let dismissed = reduce_navigation(&second, NavigationEvent::DismissModal)?;
    assert_eq!(dismissed, first);
    Ok(())
}

#[test]
fn dismiss_all_modals() -> Result<(), Box<dyn std::error::Error>> {
    let first = reduce_navigation(
        &home_state(),
        NavigationEvent::PresentModal {
            route: AppRoute::Settings,
            presentation: ModalPresentation::Sheet,
        },
    )?;
    let second = reduce_navigation(
        &first,
        NavigationEvent::PresentModal {
            route: AppRoute::Feed,
            presentation: ModalPresentation::FullScreen,
        },
    )?;
    let dismissed = reduce_navigation(&second, NavigationEvent::DismissAllModals)?;
    assert_eq!(dismissed, home_state());
    Ok(())
}

#[test]
fn dismiss_modal_when_none_returns_no_modal_to_dismiss() -> Result<(), Box<dyn std::error::Error>> {
    assert_router_error(
        reduce_navigation(&home_state(), NavigationEvent::DismissModal),
        RouterError::NoModalToDismiss,
    )
}

#[test]
fn dismiss_all_modals_when_none_returns_no_modal_to_dismiss()
-> Result<(), Box<dyn std::error::Error>> {
    assert_router_error(
        reduce_navigation(&home_state(), NavigationEvent::DismissAllModals),
        RouterError::NoModalToDismiss,
    )
}

#[test]
fn switch_tab_in_single_stack_returns_tabs_not_configured() -> Result<(), Box<dyn std::error::Error>>
{
    let tab_id = TabId::new("home")?;
    assert_router_error(
        reduce_navigation(&home_state(), NavigationEvent::SwitchTab { tab_id }),
        RouterError::TabsNotConfigured,
    )
}

#[test]
fn back_dismisses_top_modal_first() -> Result<(), Box<dyn std::error::Error>> {
    let initial = stack_state(
        vec![AppRoute::Home, AppRoute::Feed],
        vec![ModalEntry::new(
            AppRoute::Settings,
            ModalPresentation::Sheet,
        )],
    );
    let next = reduce_navigation(&initial, NavigationEvent::Back)?;
    assert_eq!(
        next,
        stack_state(vec![AppRoute::Home, AppRoute::Feed], Vec::new())
    );
    let popped = reduce_navigation(&next, NavigationEvent::Back)?;
    assert_eq!(popped, home_state());
    Ok(())
}

#[test]
fn with_tabs_preserves_stacks_when_switching() -> Result<(), Box<dyn std::error::Error>> {
    let initial = tabbed_state()?;
    assert_eq!(initial.active_tab().map(|id| id.as_str()), Some("home"));
    assert_eq!(tab_routes(&initial, "home")?, vec![AppRoute::Home]);
    assert_eq!(tab_routes(&initial, "feed")?, vec![AppRoute::Feed]);
    assert_eq!(tab_routes(&initial, "settings")?, vec![AppRoute::Settings]);

    let home_pushed = reduce_navigation(
        &initial,
        NavigationEvent::Push {
            route: AppRoute::ItemDetail {
                id: "42".to_string(),
                section: Some("news".to_string()),
            },
        },
    )?;
    assert_eq!(
        tab_routes(&home_pushed, "home")?,
        vec![
            AppRoute::Home,
            AppRoute::ItemDetail {
                id: "42".to_string(),
                section: Some("news".to_string())
            }
        ]
    );
    assert_eq!(tab_routes(&home_pushed, "feed")?, vec![AppRoute::Feed]);

    let feed_id = TabId::new("feed")?;
    let switched = reduce_navigation(&home_pushed, NavigationEvent::SwitchTab { tab_id: feed_id })?;
    assert_eq!(switched.active_tab().map(|id| id.as_str()), Some("feed"));
    assert_eq!(switched.active_stack_top()?, &AppRoute::Feed);

    let feed_pushed = reduce_navigation(
        &switched,
        NavigationEvent::Push {
            route: AppRoute::ItemDetail {
                id: "7".to_string(),
                section: None,
            },
        },
    )?;
    let home_id = TabId::new("home")?;
    let back_home =
        reduce_navigation(&feed_pushed, NavigationEvent::SwitchTab { tab_id: home_id })?;
    assert_eq!(
        tab_routes(&back_home, "home")?,
        vec![
            AppRoute::Home,
            AppRoute::ItemDetail {
                id: "42".to_string(),
                section: Some("news".to_string())
            }
        ]
    );
    assert_eq!(
        tab_routes(&back_home, "feed")?,
        vec![
            AppRoute::Feed,
            AppRoute::ItemDetail {
                id: "7".to_string(),
                section: None
            }
        ]
    );
    let home_popped = reduce_navigation(&back_home, NavigationEvent::Pop)?;
    assert_eq!(tab_routes(&home_popped, "home")?, vec![AppRoute::Home]);
    assert_eq!(
        tab_routes(&home_popped, "feed")?,
        vec![
            AppRoute::Feed,
            AppRoute::ItemDetail {
                id: "7".to_string(),
                section: None
            }
        ]
    );
    Ok(())
}

#[test]
fn modals_over_tabbed_navigation_dismissed_via_back() -> Result<(), Box<dyn std::error::Error>> {
    let initial = tabbed_state()?;
    let with_modal = reduce_navigation(
        &initial,
        NavigationEvent::PresentModal {
            route: AppRoute::Settings,
            presentation: ModalPresentation::Sheet,
        },
    )?;
    assert_eq!(with_modal.active_route()?, &AppRoute::Settings);
    let dismissed = reduce_navigation(&with_modal, NavigationEvent::Back)?;
    assert_eq!(dismissed, initial);
    Ok(())
}

#[test]
fn modals_over_tabbed_navigation_dismissed_via_dismiss_modal()
-> Result<(), Box<dyn std::error::Error>> {
    let initial = tabbed_state()?;
    let with_modal = reduce_navigation(
        &initial,
        NavigationEvent::PresentModal {
            route: AppRoute::Settings,
            presentation: ModalPresentation::FullScreen,
        },
    )?;
    let dismissed = reduce_navigation(&with_modal, NavigationEvent::DismissModal)?;
    assert_eq!(dismissed, initial);
    Ok(())
}

#[test]
fn with_tabs_empty_tabs_returns_empty_tabs() -> Result<(), Box<dyn std::error::Error>> {
    let active = TabId::new("home")?;
    assert_router_error(
        NavigationState::with_tabs(Vec::new(), active),
        RouterError::EmptyTabs,
    )
}

#[test]
fn with_tabs_empty_tab_id_returns_empty_tab_id() -> Result<(), Box<dyn std::error::Error>> {
    let active = TabId::new("home")?;
    assert_router_error(
        NavigationState::with_tabs(
            vec![(
                TabId {
                    value: " ".to_string(),
                },
                AppRoute::Home,
            )],
            active,
        ),
        RouterError::EmptyTabId,
    )
}

#[test]
fn with_tabs_duplicate_tab_id_returns_duplicate_tab_id() -> Result<(), Box<dyn std::error::Error>> {
    let home_id = TabId::new("home")?;
    assert_router_error(
        NavigationState::with_tabs(
            vec![(home_id.clone(), AppRoute::Home), (home_id, AppRoute::Feed)],
            TabId::new("home")?,
        ),
        RouterError::DuplicateTabId {
            tab_id: "home".to_string(),
        },
    )
}

#[test]
fn with_tabs_unknown_active_tab_returns_unknown_tab() -> Result<(), Box<dyn std::error::Error>> {
    assert_router_error(
        NavigationState::with_tabs(
            vec![
                (TabId::new("home")?, AppRoute::Home),
                (TabId::new("feed")?, AppRoute::Feed),
            ],
            TabId::new("missing")?,
        ),
        RouterError::UnknownTab {
            tab_id: "missing".to_string(),
        },
    )
}

#[test]
fn switch_tab_unknown_returns_unknown_tab() -> Result<(), Box<dyn std::error::Error>> {
    let initial = tabbed_state()?;
    let tab_id = TabId::new("missing")?;
    assert_router_error(
        reduce_navigation(&initial, NavigationEvent::SwitchTab { tab_id }),
        RouterError::UnknownTab {
            tab_id: "missing".to_string(),
        },
    )
}

#[test]
fn switch_tab_empty_id_returns_empty_tab_id() -> Result<(), Box<dyn std::error::Error>> {
    let initial = tabbed_state()?;
    assert_router_error(
        reduce_navigation(
            &initial,
            NavigationEvent::SwitchTab {
                tab_id: TabId {
                    value: String::new(),
                },
            },
        ),
        RouterError::EmptyTabId,
    )
}

#[test]
fn deserialized_empty_stack_returns_empty_stack_error() -> Result<(), Box<dyn std::error::Error>> {
    let json = r#"{"root":{"kind":"stack","stack":{"routes":[]}},"modals":[]}"#;
    let state: NavigationState<AppRoute> = serde_json::from_str(json)?;
    match state.validate() {
        Err(RouterError::EmptyStack) => {}
        Err(other) => return Err(format!("unexpected validate error: {other:?}").into()),
        Ok(()) => return Err("expected EmptyStack from validate".into()),
    }
    match reduce_navigation(&state, NavigationEvent::Back) {
        Err(RouterError::EmptyStack) => Ok(()),
        Err(other) => Err(format!("unexpected reduce error: {other:?}").into()),
        Ok(_) => Err("expected EmptyStack from reduce_navigation".into()),
    }
}

#[test]
fn deserialized_unknown_active_tab_returns_unknown_tab_error()
-> Result<(), Box<dyn std::error::Error>> {
    let json = r#"{"root":{"kind":"tabs","active_tab":{"value":"missing"},"tabs":[{"id":{"value":"home"},"stack":{"routes":["Home"]}}]},"modals":[]}"#;
    let state: NavigationState<AppRoute> = serde_json::from_str(json)?;
    match state.validate() {
        Err(RouterError::UnknownTab { tab_id }) => {
            assert_eq!(tab_id, "missing");
        }
        Err(other) => return Err(format!("unexpected validate error: {other:?}").into()),
        Ok(()) => return Err("expected UnknownTab from validate".into()),
    }
    match reduce_navigation(&state, NavigationEvent::Back) {
        Err(RouterError::UnknownTab { tab_id }) => {
            assert_eq!(tab_id, "missing");
            Ok(())
        }
        Err(other) => Err(format!("unexpected reduce error: {other:?}").into()),
        Ok(_) => Err("expected UnknownTab from reduce_navigation".into()),
    }
}

#[test]
fn deserialized_duplicate_tab_id_returns_duplicate_tab_id_error()
-> Result<(), Box<dyn std::error::Error>> {
    let json = r#"{"root":{"kind":"tabs","active_tab":{"value":"home"},"tabs":[{"id":{"value":"home"},"stack":{"routes":["Home"]}},{"id":{"value":"home"},"stack":{"routes":["Feed"]}}]},"modals":[]}"#;
    let state: NavigationState<AppRoute> = serde_json::from_str(json)?;
    match state.validate() {
        Err(RouterError::DuplicateTabId { tab_id }) => {
            assert_eq!(tab_id, "home");
            Ok(())
        }
        Err(other) => Err(format!("unexpected validate error: {other:?}").into()),
        Ok(()) => Err("expected DuplicateTabId from validate".into()),
    }
}

#[test]
fn deserialized_empty_tabs_returns_empty_tabs_error() -> Result<(), Box<dyn std::error::Error>> {
    let json = r#"{"root":{"kind":"tabs","active_tab":{"value":"home"},"tabs":[]},"modals":[]}"#;
    let state: NavigationState<AppRoute> = serde_json::from_str(json)?;
    match state.validate() {
        Err(RouterError::EmptyTabs) => Ok(()),
        Err(other) => Err(format!("unexpected validate error: {other:?}").into()),
        Ok(()) => Err("expected EmptyTabs from validate".into()),
    }
}

#[test]
fn store_dispatch_valid_events_updates_snapshot_revision_and_observer()
-> Result<(), Box<dyn std::error::Error>> {
    let store = Store::new(RouterReducer::<AppRoute>::new(), home_state());
    let observer = RecordingObserver::default();
    let _observer_id = store.add_observer(observer.clone());

    let initial_snapshot = store.snapshot();
    assert_eq!(initial_snapshot.revision, 0);
    assert_eq!(initial_snapshot.state, home_state());

    match store.dispatch(NavigationEvent::Push {
        route: AppRoute::Feed,
    }) {
        Ok(_) => {}
        Err(err) => return Err(format!("push dispatch failed: {err:?}").into()),
    }
    let after_push = store.snapshot();
    assert_eq!(after_push.revision, 1);
    assert_eq!(
        after_push.state,
        stack_state(vec![AppRoute::Home, AppRoute::Feed], Vec::new())
    );

    let guard = match observer.snapshots.lock() {
        Ok(guard) => guard,
        Err(_) => return Err("observer lock poisoned".into()),
    };
    assert_eq!(guard.len(), 1);
    assert_eq!(guard[0].revision, 1);
    assert_eq!(
        guard[0].state,
        stack_state(vec![AppRoute::Home, AppRoute::Feed], Vec::new())
    );
    drop(guard);

    match store.dispatch(NavigationEvent::Pop) {
        Ok(_) => {}
        Err(err) => return Err(format!("pop dispatch failed: {err:?}").into()),
    }
    assert_eq!(store.snapshot().revision, 2);
    assert_eq!(store.snapshot().state, home_state());

    let guard = match observer.snapshots.lock() {
        Ok(guard) => guard,
        Err(_) => return Err("observer lock poisoned".into()),
    };
    assert_eq!(guard.len(), 2);
    assert_eq!(guard[1].revision, 2);
    assert_eq!(guard[1].state, home_state());
    Ok(())
}

#[test]
fn store_dispatch_invalid_back_at_root_leaves_state_untouched()
-> Result<(), Box<dyn std::error::Error>> {
    let store = Store::new(RouterReducer::<AppRoute>::new(), home_state());
    match store.dispatch(NavigationEvent::Back) {
        Err(StoreError::Reducer(RouterError::CannotPopRoot)) => {}
        Err(other) => return Err(format!("unexpected dispatch error: {other:?}").into()),
        Ok(_) => return Err("expected dispatch error for Back at root".into()),
    }
    assert_eq!(store.snapshot().state, home_state());
    assert_eq!(store.snapshot().revision, 0);
    Ok(())
}

#[test]
fn store_dispatch_invalid_dismiss_modal_leaves_state_untouched()
-> Result<(), Box<dyn std::error::Error>> {
    let store = Store::new(RouterReducer::<AppRoute>::new(), home_state());
    match store.dispatch(NavigationEvent::DismissModal) {
        Err(StoreError::Reducer(RouterError::NoModalToDismiss)) => {}
        Err(other) => return Err(format!("unexpected dispatch error: {other:?}").into()),
        Ok(_) => return Err("expected dispatch error for DismissModal with no modal".into()),
    }
    assert_eq!(store.snapshot().state, home_state());
    assert_eq!(store.snapshot().revision, 0);
    Ok(())
}

#[test]
fn verify_reducer_transition_push_and_pop() -> Result<(), Box<dyn std::error::Error>> {
    let reducer = RouterReducer::<AppRoute>::new();
    let expected = stack_state(vec![AppRoute::Home, AppRoute::Feed], Vec::new());
    let transition = match verify_reducer_transition(
        &reducer,
        &home_state(),
        NavigationEvent::Push {
            route: AppRoute::Feed,
        },
        &expected,
        &[],
    ) {
        Ok(transition) => transition,
        Err(mismatch) => {
            return Err(format!("verify_reducer_transition failed: {mismatch:?}").into());
        }
    };
    assert_eq!(transition.state, expected);
    assert_eq!(transition.effects.len(), 0);

    let popped = match verify_reducer_transition(
        &reducer,
        &expected,
        NavigationEvent::Pop,
        &home_state(),
        &[],
    ) {
        Ok(transition) => transition,
        Err(mismatch) => {
            return Err(format!("verify_reducer_transition for Pop failed: {mismatch:?}").into());
        }
    };
    assert_eq!(popped.state, home_state());
    Ok(())
}

#[test]
fn verify_reducer_transition_modal_and_switch_tab() -> Result<(), Box<dyn std::error::Error>> {
    let reducer = RouterReducer::<AppRoute>::new();
    let initial = tabbed_state()?;
    let with_modal = reduce_navigation(
        &initial,
        NavigationEvent::PresentModal {
            route: AppRoute::Settings,
            presentation: ModalPresentation::Sheet,
        },
    )?;
    let transition = match verify_reducer_transition(
        &reducer,
        &initial,
        NavigationEvent::PresentModal {
            route: AppRoute::Settings,
            presentation: ModalPresentation::Sheet,
        },
        &with_modal,
        &[],
    ) {
        Ok(transition) => transition,
        Err(mismatch) => {
            return Err(format!("verify_reducer_transition for modal failed: {mismatch:?}").into());
        }
    };
    assert_eq!(transition.state, with_modal);

    let feed_id = TabId::new("feed")?;
    let switched = reduce_navigation(
        &initial,
        NavigationEvent::SwitchTab {
            tab_id: feed_id.clone(),
        },
    )?;
    let transition = match verify_reducer_transition(
        &reducer,
        &initial,
        NavigationEvent::SwitchTab { tab_id: feed_id },
        &switched,
        &[],
    ) {
        Ok(transition) => transition,
        Err(mismatch) => {
            return Err(
                format!("verify_reducer_transition for SwitchTab failed: {mismatch:?}").into(),
            );
        }
    };
    assert_eq!(transition.state, switched);
    Ok(())
}

#[test]
fn verify_reducer_error_back_at_root_and_dismiss_modal() -> Result<(), Box<dyn std::error::Error>> {
    let reducer = RouterReducer::<AppRoute>::new();
    let error = match verify_reducer_error(
        &reducer,
        &home_state(),
        NavigationEvent::Back,
        &RouterError::CannotPopRoot,
    ) {
        Ok(error) => error,
        Err(mismatch) => {
            return Err(format!("verify_reducer_error for Back failed: {mismatch:?}").into());
        }
    };
    assert_eq!(error, RouterError::CannotPopRoot);

    let error = match verify_reducer_error(
        &reducer,
        &home_state(),
        NavigationEvent::DismissModal,
        &RouterError::NoModalToDismiss,
    ) {
        Ok(error) => error,
        Err(mismatch) => {
            return Err(
                format!("verify_reducer_error for DismissModal failed: {mismatch:?}").into(),
            );
        }
    };
    assert_eq!(error, RouterError::NoModalToDismiss);

    let tab_id = TabId::new("home")?;
    let error = match verify_reducer_error(
        &reducer,
        &home_state(),
        NavigationEvent::SwitchTab { tab_id },
        &RouterError::TabsNotConfigured,
    ) {
        Ok(error) => error,
        Err(mismatch) => {
            return Err(format!("verify_reducer_error for SwitchTab failed: {mismatch:?}").into());
        }
    };
    assert_eq!(error, RouterError::TabsNotConfigured);
    Ok(())
}

#[test]
fn golden_record_and_replay_multi_step_navigation_sequence()
-> Result<(), Box<dyn std::error::Error>> {
    let initial = tabbed_state()?;
    let home_id = TabId::new("home")?;
    let feed_id = TabId::new("feed")?;
    let inputs = vec![
        (
            Some("push item on home".to_string()),
            GoldenInput::Event {
                event: NavigationEvent::Push {
                    route: AppRoute::ItemDetail {
                        id: "42".to_string(),
                        section: Some("news".to_string()),
                    },
                },
            },
        ),
        (
            Some("present modal".to_string()),
            GoldenInput::Event {
                event: NavigationEvent::PresentModal {
                    route: AppRoute::Settings,
                    presentation: ModalPresentation::Sheet,
                },
            },
        ),
        (
            Some("back dismisses modal".to_string()),
            GoldenInput::Event {
                event: NavigationEvent::Back,
            },
        ),
        (
            Some("switch to feed".to_string()),
            GoldenInput::Event {
                event: NavigationEvent::SwitchTab {
                    tab_id: feed_id.clone(),
                },
            },
        ),
        (
            Some("push item on feed".to_string()),
            GoldenInput::Event {
                event: NavigationEvent::Push {
                    route: AppRoute::ItemDetail {
                        id: "7".to_string(),
                        section: None,
                    },
                },
            },
        ),
        (
            Some("back pops feed item".to_string()),
            GoldenInput::Event {
                event: NavigationEvent::Back,
            },
        ),
        (
            Some("switch back home".to_string()),
            GoldenInput::Event {
                event: NavigationEvent::SwitchTab {
                    tab_id: home_id.clone(),
                },
            },
        ),
        (
            Some("back pops home item".to_string()),
            GoldenInput::Event {
                event: NavigationEvent::Back,
            },
        ),
        (
            Some("back at root is invalid".to_string()),
            GoldenInput::Event {
                event: NavigationEvent::Back,
            },
        ),
        (
            Some("push compose after error".to_string()),
            GoldenInput::Event {
                event: NavigationEvent::Push {
                    route: AppRoute::Compose {
                        draft_id: "draft-1".to_string(),
                    },
                },
            },
        ),
    ];
    let sequence = record_golden_sequence(
        RouterReducer::<AppRoute>::new(),
        "tabbed navigation with modal and invalid back",
        Some("Deterministic multi-step navigation sequence".to_string()),
        initial.clone(),
        initial,
        inputs,
        golden_next_navigation,
    );
    let json = serialize_golden_sequence(&sequence)?;
    let parsed = parse_golden_sequence::<
        NavigationState<AppRoute>,
        NavigationEvent<AppRoute>,
        RouterEffect,
        NavigationState<AppRoute>,
        RouterError,
    >(&json)?;
    assert_eq!(parsed, sequence);
    match replay_golden_sequence(
        RouterReducer::<AppRoute>::new(),
        &parsed,
        golden_next_navigation,
    ) {
        Ok(()) => Ok(()),
        Err(err) => Err(format!("golden replay failed: {err:?}").into()),
    }
}

#[test]
fn golden_replay_detects_tampered_expected_state() -> Result<(), Box<dyn std::error::Error>> {
    let sequence = record_golden_sequence(
        RouterReducer::<AppRoute>::new(),
        "single push",
        None,
        home_state(),
        home_state(),
        vec![(
            None,
            GoldenInput::Event {
                event: NavigationEvent::Push {
                    route: AppRoute::Feed,
                },
            },
        )],
        golden_next_navigation,
    );
    let json = serialize_golden_sequence(&sequence)?;
    let mut parsed = parse_golden_sequence::<
        NavigationState<AppRoute>,
        NavigationEvent<AppRoute>,
        RouterEffect,
        NavigationState<AppRoute>,
        RouterError,
    >(&json)?;
    if parsed.steps.is_empty() {
        return Err("expected at least one golden step".into());
    }
    parsed.steps[0].expected.state = home_state();
    match replay_golden_sequence(
        RouterReducer::<AppRoute>::new(),
        &parsed,
        golden_next_navigation,
    ) {
        Err(GoldenReplayError::StepMismatch { step_index, .. }) => {
            assert_eq!(step_index, 0);
            Ok(())
        }
        Err(other) => Err(format!("expected StepMismatch, got {other:?}").into()),
        Ok(()) => Err("expected replay to fail after tampering".into()),
    }
}
