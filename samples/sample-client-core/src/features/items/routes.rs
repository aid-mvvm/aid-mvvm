use aid_mvvm_router::{
    ModalEntry, NavigationEvent, NavigationStack, NavigationState, ResolvedNavigationTransition,
    Route, RouterError, SerializedRoute, TabId, reduce_navigation,
};
use serde::{Deserialize, Serialize};

use super::state::ItemsError;

#[cfg_attr(not(target_arch = "wasm32"), derive(uniffi::Enum))]
#[cfg_attr(target_arch = "wasm32", derive(tsify::Tsify))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ItemsRoute {
    List,
    Detail { item_id: String },
}

#[cfg_attr(not(target_arch = "wasm32"), derive(uniffi::Record))]
#[cfg_attr(target_arch = "wasm32", derive(tsify::Tsify))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemsModalEntry {
    pub stack: Vec<ItemsRoute>,
    pub presentation: aid_mvvm_router::ModalPresentation,
}

#[cfg_attr(not(target_arch = "wasm32"), derive(uniffi::Record))]
#[cfg_attr(target_arch = "wasm32", derive(tsify::Tsify))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemsNavigationState {
    pub active_tab: Option<TabId>,
    pub active_stack: Vec<ItemsRoute>,
    pub modals: Vec<ItemsModalEntry>,
    pub current_route: ItemsRoute,
    pub serialized_current: SerializedRoute,
    #[serde(default)]
    pub last_transition: Option<ResolvedNavigationTransition>,
}

#[cfg_attr(not(target_arch = "wasm32"), derive(uniffi::Enum))]
#[cfg_attr(target_arch = "wasm32", derive(tsify::Tsify))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ItemsNavigationAction {
    Push {
        route: ItemsRoute,
    },
    Pop,
    Back,
    PopToRoot,
    PresentModal {
        route: ItemsRoute,
        presentation: aid_mvvm_router::ModalPresentation,
    },
    DismissModal,
    Reset {
        root: ItemsRoute,
    },
}

impl Route for ItemsRoute {
    fn to_serialized(&self) -> SerializedRoute {
        match self {
            Self::List => SerializedRoute {
                path: "/items".to_owned(),
                params: Vec::new(),
            },
            Self::Detail { item_id } => SerializedRoute {
                path: "/items/detail".to_owned(),
                params: vec![aid_mvvm_router::RouteParam {
                    key: "id".to_owned(),
                    value: item_id.clone(),
                }],
            },
        }
    }

    fn from_serialized(serialized: &SerializedRoute) -> Result<Self, RouterError> {
        serialized.validate()?;
        match serialized.path.as_str() {
            "/items" => Ok(Self::List),
            "/items/detail" => {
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
                Ok(Self::Detail {
                    item_id: item_id.to_owned(),
                })
            }
            _ => Err(RouterError::UnknownRoute {
                path: serialized.path.clone(),
            }),
        }
    }
}

pub fn action_to_event(action: ItemsNavigationAction) -> NavigationEvent<ItemsRoute> {
    match action {
        ItemsNavigationAction::Push { route } => NavigationEvent::Push { route },
        ItemsNavigationAction::Pop => NavigationEvent::Pop,
        ItemsNavigationAction::Back => NavigationEvent::Back,
        ItemsNavigationAction::PopToRoot => NavigationEvent::PopToRoot,
        ItemsNavigationAction::PresentModal {
            route,
            presentation,
        } => NavigationEvent::PresentModal {
            route,
            presentation,
        },
        ItemsNavigationAction::DismissModal => NavigationEvent::DismissModal,
        ItemsNavigationAction::Reset { root } => NavigationEvent::Reset { root },
    }
}

pub fn initial_navigation() -> NavigationState<ItemsRoute> {
    NavigationState::with_root(ItemsRoute::List)
}

pub fn project_navigation(state: &NavigationState<ItemsRoute>) -> ItemsNavigationState {
    project_navigation_with_transition(state, None)
}

pub fn project_navigation_with_transition(
    state: &NavigationState<ItemsRoute>,
    last_transition: Option<ResolvedNavigationTransition>,
) -> ItemsNavigationState {
    let active_stack = state
        .active_stack()
        .map(|stack| stack.routes.clone())
        .unwrap_or_default();
    let current_route = state.active_route().cloned().unwrap_or(ItemsRoute::List);
    ItemsNavigationState {
        active_tab: state.active_tab().cloned(),
        active_stack,
        modals: state
            .modals()
            .iter()
            .map(|modal| ItemsModalEntry {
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
    projection: &ItemsNavigationState,
) -> Result<NavigationState<ItemsRoute>, ItemsError> {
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

pub fn parse_items_deep_link(url: &str) -> Result<ItemsRoute, ItemsError> {
    aid_mvvm_router::parse_deep_link::<ItemsRoute>(url).map_err(ItemsError::from)
}

pub fn apply_navigation(
    projection: &ItemsNavigationState,
    event: NavigationEvent<ItemsRoute>,
) -> Result<ItemsNavigationState, ItemsError> {
    let navigation = navigation_from_projection(projection)?;
    let next = reduce_navigation(&navigation, event)?;
    Ok(project_navigation(&next))
}
