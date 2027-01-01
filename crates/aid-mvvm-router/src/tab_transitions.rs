use serde::{Deserialize, Serialize};

use crate::error::RouterError;
use crate::event::NavigationCommand;
use crate::route::{Route, SerializedRoute};
use crate::state::NavigationState;
use crate::tabs::{
    SerializedNavigationEvent, SerializedNavigationState, SerializedTabWorkspace,
    SerializedTabWorkspaceEvent, TabWorkspace, TabWorkspaceEffect, TabWorkspaceEvent,
    reduce_tab_workspace,
};
use crate::transition::{
    NavigationTransition, NavigationTransitionDefaults, NavigationTransitionKind,
    ResolvedNavigationTransition,
};
use crate::transition_resolve::{reduce_navigation_command, resolve_navigation_transition};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(bound(deserialize = "R: serde::Deserialize<'de>"))]
pub struct TabWorkspaceCommand<R> {
    pub event: TabWorkspaceEvent<R>,
    #[serde(default)]
    pub transition: Option<NavigationTransition>,
}

impl<R> TabWorkspaceCommand<R> {
    pub fn new(event: TabWorkspaceEvent<R>) -> Self {
        Self {
            event,
            transition: None,
        }
    }

    pub fn with_transition(event: TabWorkspaceEvent<R>, transition: NavigationTransition) -> Self {
        Self {
            event,
            transition: Some(transition),
        }
    }
}

impl<R> From<TabWorkspaceEvent<R>> for TabWorkspaceCommand<R> {
    fn from(event: TabWorkspaceEvent<R>) -> Self {
        Self::new(event)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(bound(deserialize = "R: serde::Deserialize<'de>"))]
pub struct TabWorkspaceReduction<R> {
    pub state: TabWorkspace<R>,
    pub effects: Vec<TabWorkspaceEffect>,
    pub transition: Option<ResolvedNavigationTransition>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SerializedNavigationCommand {
    pub event: SerializedNavigationEvent,
    #[serde(default)]
    pub transition: Option<NavigationTransition>,
}

#[cfg_attr(
    all(feature = "uniffi", not(target_arch = "wasm32")),
    derive(uniffi::Record)
)]
#[cfg_attr(all(feature = "wasm", target_arch = "wasm32"), derive(tsify::Tsify))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SerializedNavigationCommandOutcome {
    pub state: SerializedNavigationState,
    pub transition: Option<ResolvedNavigationTransition>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SerializedTabWorkspaceCommand {
    pub event: SerializedTabWorkspaceEvent,
    #[serde(default)]
    pub transition: Option<NavigationTransition>,
}

#[cfg_attr(
    all(feature = "uniffi", not(target_arch = "wasm32")),
    derive(uniffi::Record)
)]
#[cfg_attr(all(feature = "wasm", target_arch = "wasm32"), derive(tsify::Tsify))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SerializedTabWorkspaceCommandOutcome {
    pub state: SerializedTabWorkspace,
    pub effects: Vec<TabWorkspaceEffect>,
    pub transition: Option<ResolvedNavigationTransition>,
}

fn active_route<R: Clone>(state: &TabWorkspace<R>) -> Option<R> {
    state
        .active_navigation()
        .ok()
        .and_then(|nav| nav.active_route().ok().cloned())
}

fn tab_route<R: Clone>(state: &TabWorkspace<R>, tab_id: &crate::state::TabId) -> Option<R> {
    state
        .tab(tab_id)
        .and_then(|tab| tab.navigation.active_route().ok().cloned())
}

fn resolve<R: Route>(
    kind: NavigationTransitionKind,
    route: Option<&R>,
    command_transition: Option<&NavigationTransition>,
    defaults: &NavigationTransitionDefaults,
    next_sequence_id: &mut u64,
) -> Result<ResolvedNavigationTransition, RouterError> {
    resolve_navigation_transition(
        kind,
        route,
        command_transition,
        None,
        defaults,
        None,
        next_sequence_id,
    )
}

pub fn reduce_tab_workspace_command<R: Route>(
    state: &TabWorkspace<R>,
    command: TabWorkspaceCommand<R>,
    defaults: &NavigationTransitionDefaults,
    next_sequence_id: &mut u64,
) -> Result<TabWorkspaceReduction<R>, RouterError> {
    defaults.validate()?;
    if let Some(t) = &command.transition {
        t.validate()?;
    }
    match command.event {
        TabWorkspaceEvent::Navigate { event } => {
            let previous_navigation = state.active_navigation()?.clone();
            let (next, effects) = reduce_tab_workspace(
                state,
                TabWorkspaceEvent::Navigate {
                    event: event.clone(),
                },
            )?;
            if next == *state {
                return Ok(TabWorkspaceReduction {
                    state: next,
                    effects,
                    transition: None,
                });
            }
            let reduction = reduce_navigation_command(
                &previous_navigation,
                NavigationCommand {
                    event,
                    transition: command.transition,
                },
                defaults,
                next_sequence_id,
            )?;
            Ok(TabWorkspaceReduction {
                state: next,
                effects,
                transition: reduction.transition,
            })
        }
        TabWorkspaceEvent::TrackEffect { .. } | TabWorkspaceEvent::CompleteEffect { .. } => {
            let (next, effects) = reduce_tab_workspace(state, command.event)?;
            Ok(TabWorkspaceReduction {
                state: next,
                effects,
                transition: None,
            })
        }
        event => {
            let (kind, route) = match &event {
                TabWorkspaceEvent::Open { root, .. } => (
                    NavigationTransitionKind::DocumentTabOpen,
                    Some(root.clone()),
                ),
                TabWorkspaceEvent::Select { tab_id } => (
                    NavigationTransitionKind::DocumentTabSelect,
                    tab_route(state, tab_id),
                ),
                TabWorkspaceEvent::Close { tab_id } => (
                    NavigationTransitionKind::DocumentTabClose,
                    tab_route(state, tab_id),
                ),
                TabWorkspaceEvent::CloseOthers { tab_id } => (
                    NavigationTransitionKind::DocumentTabClose,
                    tab_route(state, tab_id),
                ),
                TabWorkspaceEvent::Reorder { tab_id, .. } => (
                    NavigationTransitionKind::DocumentTabReorder,
                    tab_route(state, tab_id),
                ),
                TabWorkspaceEvent::SelectNext | TabWorkspaceEvent::SelectPrevious => (
                    NavigationTransitionKind::DocumentTabSelect,
                    active_route(state),
                ),
                TabWorkspaceEvent::OpenDeepLink { route, .. } => {
                    (NavigationTransitionKind::DeepLink, Some(route.clone()))
                }
                TabWorkspaceEvent::OpenDeepLinkStack { routes, .. } => {
                    (NavigationTransitionKind::DeepLink, routes.last().cloned())
                }
                TabWorkspaceEvent::Restore { .. } => (NavigationTransitionKind::Restore, None),
                TabWorkspaceEvent::Navigate { .. }
                | TabWorkspaceEvent::TrackEffect { .. }
                | TabWorkspaceEvent::CompleteEffect { .. } => unreachable!(),
            };
            let (next, effects) = reduce_tab_workspace(state, event)?;
            if next == *state {
                return Ok(TabWorkspaceReduction {
                    state: next,
                    effects,
                    transition: None,
                });
            }
            let transition = resolve(
                kind,
                route.as_ref(),
                command.transition.as_ref(),
                defaults,
                next_sequence_id,
            )?;
            Ok(TabWorkspaceReduction {
                state: next,
                effects,
                transition: Some(transition),
            })
        }
    }
}

pub fn reduce_serialized_navigation_command(
    state: SerializedNavigationState,
    command: SerializedNavigationCommand,
    defaults: &NavigationTransitionDefaults,
    next_sequence_id: &mut u64,
) -> Result<SerializedNavigationCommandOutcome, RouterError> {
    let generic_state: NavigationState<SerializedRoute> = state.into();
    let generic_command = NavigationCommand {
        event: command.event.into(),
        transition: command.transition,
    };
    let reduction =
        reduce_navigation_command(&generic_state, generic_command, defaults, next_sequence_id)?;
    Ok(SerializedNavigationCommandOutcome {
        state: reduction.state.into(),
        transition: reduction.transition,
    })
}

pub fn reduce_serialized_tab_workspace_command(
    state: SerializedTabWorkspace,
    command: SerializedTabWorkspaceCommand,
    defaults: &NavigationTransitionDefaults,
    next_sequence_id: &mut u64,
) -> Result<SerializedTabWorkspaceCommandOutcome, RouterError> {
    let generic_state: TabWorkspace<SerializedRoute> = state.into();
    let generic_command = TabWorkspaceCommand {
        event: command.event.into(),
        transition: command.transition,
    };
    let reduction =
        reduce_tab_workspace_command(&generic_state, generic_command, defaults, next_sequence_id)?;
    Ok(SerializedTabWorkspaceCommandOutcome {
        state: reduction.state.into(),
        effects: reduction.effects,
        transition: reduction.transition,
    })
}

#[cfg(all(feature = "wasm", target_arch = "wasm32"))]
#[cfg_attr(
    all(feature = "wasm", target_arch = "wasm32"),
    wasm_bindgen::prelude::wasm_bindgen
)]
pub fn reduce_serialized_navigation_command_json(
    state_json: &str,
    command_json: &str,
    defaults_json: &str,
    next_sequence_id: u64,
) -> Result<String, String> {
    let state: SerializedNavigationState =
        serde_json::from_str(state_json).map_err(|err| err.to_string())?;
    let command: SerializedNavigationCommand =
        serde_json::from_str(command_json).map_err(|err| err.to_string())?;
    let defaults: NavigationTransitionDefaults =
        serde_json::from_str(defaults_json).map_err(|err| err.to_string())?;
    let mut next_sequence_id = next_sequence_id;
    let outcome =
        reduce_serialized_navigation_command(state, command, &defaults, &mut next_sequence_id)
            .map_err(|err| err.to_string())?;
    serde_json::to_string(&outcome).map_err(|err| err.to_string())
}

#[cfg(all(feature = "wasm", target_arch = "wasm32"))]
#[cfg_attr(
    all(feature = "wasm", target_arch = "wasm32"),
    wasm_bindgen::prelude::wasm_bindgen
)]
pub fn reduce_serialized_tab_workspace_command_json(
    state_json: &str,
    command_json: &str,
    defaults_json: &str,
    next_sequence_id: u64,
) -> Result<String, String> {
    let state: SerializedTabWorkspace =
        serde_json::from_str(state_json).map_err(|err| err.to_string())?;
    let command: SerializedTabWorkspaceCommand =
        serde_json::from_str(command_json).map_err(|err| err.to_string())?;
    let defaults: NavigationTransitionDefaults =
        serde_json::from_str(defaults_json).map_err(|err| err.to_string())?;
    let mut next_sequence_id = next_sequence_id;
    let outcome =
        reduce_serialized_tab_workspace_command(state, command, &defaults, &mut next_sequence_id)
            .map_err(|err| err.to_string())?;
    serde_json::to_string(&outcome).map_err(|err| err.to_string())
}
