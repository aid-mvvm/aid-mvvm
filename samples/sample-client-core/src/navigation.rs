use aid_mvvm_router::{
    ModalEntry, NavigationEvent, NavigationStack, NavigationState, ResolvedNavigationTransition,
    Route, RouterError, SerializedRoute,
};

use crate::types::{
    AppModalEntry, AppNavigationAction, AppNavigationState, SampleError, SampleRoute,
};

impl Route for SampleRoute {
    fn to_serialized(&self) -> SerializedRoute {
        match self {
            Self::Home => SerializedRoute {
                path: "/home".to_owned(),
                params: Vec::new(),
            },
            Self::ItemDetail { item_id } => SerializedRoute {
                path: "/items/detail".to_owned(),
                params: vec![aid_mvvm_router::RouteParam {
                    key: "id".to_owned(),
                    value: item_id.clone(),
                }],
            },
            Self::Settings => SerializedRoute {
                path: "/settings".to_owned(),
                params: Vec::new(),
            },
            Self::HelpModal => SerializedRoute {
                path: "/help".to_owned(),
                params: Vec::new(),
            },
        }
    }

    fn from_serialized(serialized: &SerializedRoute) -> Result<Self, RouterError> {
        serialized.validate()?;
        match serialized.path.as_str() {
            "/home" => Ok(Self::Home),
            "/items/detail" | "/items" => {
                let Some(item_id) = serialized.param("id") else {
                    return Err(RouterError::RouteDeserializationFailed {
                        message: "item detail route requires an 'id' parameter".to_owned(),
                    });
                };
                if item_id.trim().is_empty() {
                    return Err(RouterError::RouteDeserializationFailed {
                        message: "item detail route requires a non-empty 'id' parameter".to_owned(),
                    });
                }
                Ok(Self::ItemDetail {
                    item_id: item_id.to_owned(),
                })
            }
            "/settings" => Ok(Self::Settings),
            "/help" => Ok(Self::HelpModal),
            _ => Err(RouterError::UnknownRoute {
                path: serialized.path.clone(),
            }),
        }
    }
}

pub fn action_to_event(action: AppNavigationAction) -> NavigationEvent<SampleRoute> {
    match action {
        AppNavigationAction::Push { route } => NavigationEvent::Push { route },
        AppNavigationAction::Pop => NavigationEvent::Pop,
        AppNavigationAction::Back => NavigationEvent::Back,
        AppNavigationAction::PopToRoot => NavigationEvent::PopToRoot,
        AppNavigationAction::PresentModal {
            route,
            presentation,
        } => NavigationEvent::PresentModal {
            route,
            presentation,
        },
        AppNavigationAction::DismissModal => NavigationEvent::DismissModal,
        AppNavigationAction::Reset { root } => NavigationEvent::Reset { root },
    }
}

pub fn initial_navigation() -> NavigationState<SampleRoute> {
    NavigationState::with_root(SampleRoute::Home)
}

pub fn project_navigation(state: &NavigationState<SampleRoute>) -> AppNavigationState {
    project_navigation_with_transition(state, None)
}

pub fn project_navigation_with_transition(
    state: &NavigationState<SampleRoute>,
    last_transition: Option<ResolvedNavigationTransition>,
) -> AppNavigationState {
    let active_stack = state
        .active_stack()
        .map(|stack| stack.routes.clone())
        .unwrap_or_default();
    let current_route = state.active_route().cloned().unwrap_or(SampleRoute::Home);
    AppNavigationState {
        active_tab: state.active_tab().cloned(),
        active_stack,
        modals: state
            .modals()
            .iter()
            .map(|modal| AppModalEntry {
                stack: modal.stack.routes.clone(),
                presentation: modal.presentation.clone(),
            })
            .collect(),
        serialized_current: current_route.to_serialized(),
        current_route,
        last_transition,
    }
}

pub fn navigation_from_projection(
    projection: &AppNavigationState,
) -> Result<NavigationState<SampleRoute>, SampleError> {
    let stack = NavigationStack::from_routes(projection.active_stack.clone())?;
    let mut state = NavigationState::with_stack(stack)?;
    let mut modals = Vec::with_capacity(projection.modals.len());
    for modal in &projection.modals {
        modals.push(ModalEntry {
            stack: NavigationStack::from_routes(modal.stack.clone())?,
            presentation: modal.presentation.clone(),
        });
    }
    state.modals = modals;
    Ok(state)
}

pub fn parse_app_deep_link(url: &str) -> Result<SampleRoute, SampleError> {
    aid_mvvm_router::parse_deep_link::<SampleRoute>(url).map_err(SampleError::from)
}
