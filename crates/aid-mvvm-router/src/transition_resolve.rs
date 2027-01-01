use serde::{Deserialize, Serialize};

use crate::coordinator::{CoordinatorError, CoordinatorId};
use crate::deep_link::{
    DEFAULT_MAX_DEEP_LINK_STACK_DEPTH, ReconstructedStack, assign_screen_ids, parse_deep_link,
};
use crate::error::RouterError;
use crate::event::{NavigationCommand, NavigationEvent};
use crate::guard::{DEFAULT_MAX_GUARD_REDIRECTS, NavigationGuard, evaluate_stack_guards};
use crate::reducer::reduce_navigation;
use crate::route::Route;
use crate::state::{ModalPresentation, NavigationState};
use crate::transition::{
    NavigationTransition, NavigationTransitionDefaults, NavigationTransitionKind,
    ResolvedNavigationTransition, TransitionDirection, TransitionTiming,
};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NavigationReduction<R> {
    pub state: NavigationState<R>,
    pub transition: Option<ResolvedNavigationTransition>,
}

pub fn built_in_default_transition(
    kind: NavigationTransitionKind,
) -> (NavigationTransition, TransitionDirection) {
    match kind {
        NavigationTransitionKind::Push
        | NavigationTransitionKind::PresentModal
        | NavigationTransitionKind::DocumentTabOpen => (
            NavigationTransition::PlatformDefault,
            TransitionDirection::Forward,
        ),
        NavigationTransitionKind::Pop
        | NavigationTransitionKind::PopToRoot
        | NavigationTransitionKind::PopToDepth
        | NavigationTransitionKind::DismissModal
        | NavigationTransitionKind::DismissAllModals
        | NavigationTransitionKind::DocumentTabClose => (
            NavigationTransition::PlatformDefault,
            TransitionDirection::Reverse,
        ),
        NavigationTransitionKind::SwitchTab
        | NavigationTransitionKind::DocumentTabSelect
        | NavigationTransitionKind::DeepLink
        | NavigationTransitionKind::Restore => {
            (NavigationTransition::None, TransitionDirection::Neutral)
        }
        NavigationTransitionKind::DocumentTabReorder => (
            NavigationTransition::PlatformDefault,
            TransitionDirection::Neutral,
        ),
        NavigationTransitionKind::Replace | NavigationTransitionKind::Reset => (
            NavigationTransition::Fade {
                timing: TransitionTiming::PlatformDefault,
            },
            TransitionDirection::Neutral,
        ),
    }
}

fn allocate_sequence_id(next_sequence_id: &mut u64) -> u64 {
    if *next_sequence_id == 0 {
        *next_sequence_id = 1;
    }
    let seq = *next_sequence_id;
    *next_sequence_id = seq.saturating_add(1);
    seq
}

pub fn resolve_navigation_transition<R: Route>(
    kind: NavigationTransitionKind,
    route: Option<&R>,
    command_override: Option<&NavigationTransition>,
    entering_transition: Option<&NavigationTransition>,
    defaults: &NavigationTransitionDefaults,
    modal_presentation: Option<ModalPresentation>,
    next_sequence_id: &mut u64,
) -> Result<ResolvedNavigationTransition, RouterError> {
    defaults.validate()?;
    if let Some(t) = command_override {
        t.validate()?;
    }
    if let Some(t) = entering_transition {
        t.validate()?;
    }
    if let Some(p) = &modal_presentation {
        p.validate()?;
    }
    let (transition, direction) = if matches!(
        kind,
        NavigationTransitionKind::DeepLink | NavigationTransitionKind::Restore
    ) {
        (
            command_override
                .cloned()
                .unwrap_or(NavigationTransition::None),
            TransitionDirection::Neutral,
        )
    } else {
        let mut resolved: Option<NavigationTransition> = None;
        if let Some(t) = command_override {
            resolved = Some(t.clone());
        } else if let Some(t) = route.and_then(|r| r.default_transition(kind)) {
            t.validate()?;
            resolved = Some(t);
        } else if matches!(
            kind,
            NavigationTransitionKind::Pop
                | NavigationTransitionKind::PopToRoot
                | NavigationTransitionKind::PopToDepth
        ) {
            if let Some(t) = entering_transition {
                resolved = Some(t.reversed());
            } else if let Some(t) =
                route.and_then(|r| r.default_transition(NavigationTransitionKind::Push))
            {
                t.validate()?;
                resolved = Some(t.reversed());
            }
        } else if matches!(
            kind,
            NavigationTransitionKind::DismissModal | NavigationTransitionKind::DismissAllModals
        ) {
            if let Some(t) = entering_transition {
                resolved = Some(t.reversed());
            } else if let Some(t) =
                route.and_then(|r| r.default_transition(NavigationTransitionKind::PresentModal))
            {
                t.validate()?;
                resolved = Some(t.reversed());
            }
        }
        if resolved.is_none() {
            if let Some(t) = defaults.for_kind(kind) {
                resolved = Some(t.clone());
            } else {
                resolved = Some(built_in_default_transition(kind).0);
            }
        }
        let transition = resolved.unwrap_or(NavigationTransition::PlatformDefault);
        let direction = if matches!(
            kind,
            NavigationTransitionKind::Pop
                | NavigationTransitionKind::PopToRoot
                | NavigationTransitionKind::PopToDepth
                | NavigationTransitionKind::DismissModal
                | NavigationTransitionKind::DismissAllModals
                | NavigationTransitionKind::DocumentTabClose
        ) {
            TransitionDirection::Reverse
        } else if matches!(
            kind,
            NavigationTransitionKind::Push
                | NavigationTransitionKind::PresentModal
                | NavigationTransitionKind::DocumentTabOpen
        ) {
            TransitionDirection::Forward
        } else {
            TransitionDirection::Neutral
        };
        (transition, direction)
    };
    let sequence_id = allocate_sequence_id(next_sequence_id);
    Ok(ResolvedNavigationTransition {
        sequence_id,
        kind,
        transition,
        direction,
        modal_presentation,
    })
}

fn targeted_top<R: Clone>(state: &NavigationState<R>) -> Option<R> {
    if let Some(modal) = state.modals.last() {
        modal.stack.top().ok().cloned()
    } else {
        state.active_stack_top().ok().cloned()
    }
}

fn modal_root<R: Clone>(state: &NavigationState<R>) -> Option<R> {
    state
        .modals
        .last()
        .and_then(|m| m.stack.root().ok().cloned())
}

fn modal_presentation_of<R>(state: &NavigationState<R>) -> Option<ModalPresentation> {
    state.modals.last().map(|m| m.presentation.clone())
}

fn kind_and_route<R: Clone>(
    state: &NavigationState<R>,
    event: &NavigationEvent<R>,
) -> (
    NavigationTransitionKind,
    Option<R>,
    Option<ModalPresentation>,
) {
    match event {
        NavigationEvent::Push { .. } => (NavigationTransitionKind::Push, None, None),
        NavigationEvent::Back => {
            if let Some(modal) = state.modals.last() {
                if modal.stack.depth() > 1 {
                    (NavigationTransitionKind::Pop, targeted_top(state), None)
                } else {
                    (
                        NavigationTransitionKind::DismissModal,
                        modal_root(state),
                        Some(modal.presentation.clone()),
                    )
                }
            } else {
                (NavigationTransitionKind::Pop, targeted_top(state), None)
            }
        }
        NavigationEvent::Pop | NavigationEvent::PopToRoot | NavigationEvent::PopToDepth { .. } => {
            let kind = match event {
                NavigationEvent::Pop => NavigationTransitionKind::Pop,
                NavigationEvent::PopToRoot => NavigationTransitionKind::PopToRoot,
                _ => NavigationTransitionKind::PopToDepth,
            };
            (kind, targeted_top(state), None)
        }
        NavigationEvent::Replace { .. } => (NavigationTransitionKind::Replace, None, None),
        NavigationEvent::Reset { .. } => (NavigationTransitionKind::Reset, None, None),
        NavigationEvent::ReplaceStack { routes } => (
            NavigationTransitionKind::DeepLink,
            routes.last().cloned(),
            None,
        ),
        NavigationEvent::PresentModal { presentation, .. } => (
            NavigationTransitionKind::PresentModal,
            None,
            Some(presentation.clone()),
        ),
        NavigationEvent::DismissModal => (
            NavigationTransitionKind::DismissModal,
            modal_root(state),
            modal_presentation_of(state),
        ),
        NavigationEvent::DismissAllModals => (
            NavigationTransitionKind::DismissAllModals,
            modal_root(state),
            modal_presentation_of(state),
        ),
        NavigationEvent::SwitchTab { .. } => (NavigationTransitionKind::SwitchTab, None, None),
    }
}

pub fn reduce_navigation_command<R: Route>(
    state: &NavigationState<R>,
    command: NavigationCommand<R>,
    defaults: &NavigationTransitionDefaults,
    next_sequence_id: &mut u64,
) -> Result<NavigationReduction<R>, RouterError> {
    defaults.validate()?;
    if let Some(t) = &command.transition {
        t.validate()?;
    }
    let (kind, route_opt, modal_presentation) = kind_and_route(state, &command.event);
    let route: Option<R> = match &command.event {
        NavigationEvent::Push { route } => Some(route.clone()),
        NavigationEvent::Replace { route } => Some(route.clone()),
        NavigationEvent::Reset { root } => Some(root.clone()),
        NavigationEvent::PresentModal { route, .. } => Some(route.clone()),
        _ => route_opt,
    };
    let next = reduce_navigation(state, command.event)?;
    if next == *state {
        return Ok(NavigationReduction {
            state: next,
            transition: None,
        });
    }
    let resolved = resolve_navigation_transition(
        kind,
        route.as_ref(),
        command.transition.as_ref(),
        None,
        defaults,
        modal_presentation,
        next_sequence_id,
    )?;
    Ok(NavigationReduction {
        state: next,
        transition: Some(resolved),
    })
}

pub fn reduce_navigation_deep_link<R: Route>(
    state: &NavigationState<R>,
    event: NavigationEvent<R>,
    defaults: &NavigationTransitionDefaults,
    next_sequence_id: &mut u64,
) -> Result<NavigationReduction<R>, RouterError> {
    defaults.validate()?;
    let next = reduce_navigation(state, event)?;
    if next == *state {
        return Ok(NavigationReduction {
            state: next,
            transition: None,
        });
    }
    let resolved = resolve_navigation_transition::<R>(
        NavigationTransitionKind::DeepLink,
        None,
        None,
        None,
        defaults,
        None,
        next_sequence_id,
    )?;
    Ok(NavigationReduction {
        state: next,
        transition: Some(resolved),
    })
}

/// Reduce an event without a `Route` bound, resolving a transition from
/// `defaults` only when the state changes. `next_sequence_id` is advanced
/// only on a state change.
pub(crate) fn reduce_navigation_event_without_route_defaults<R: Clone + PartialEq>(
    state: &NavigationState<R>,
    event: NavigationEvent<R>,
    defaults: &NavigationTransitionDefaults,
    next_sequence_id: &mut u64,
) -> Result<NavigationReduction<R>, RouterError> {
    defaults.validate()?;
    let (kind, _route, modal_presentation) = kind_and_route(state, &event);
    let next = reduce_navigation(state, event)?;
    if next == *state {
        return Ok(NavigationReduction {
            state: next,
            transition: None,
        });
    }
    let resolved = resolve_navigation_transition::<SerializedRoutePlaceholder>(
        kind,
        None,
        None,
        None,
        defaults,
        modal_presentation,
        next_sequence_id,
    )?;
    Ok(NavigationReduction {
        state: next,
        transition: Some(resolved),
    })
}

// Placeholder route type used only to reuse resolve_navigation_transition without R: Route.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct SerializedRoutePlaceholder;
impl Route for SerializedRoutePlaceholder {
    fn to_serialized(&self) -> crate::route::SerializedRoute {
        crate::route::SerializedRoute {
            path: "/".to_owned(),
            params: Vec::new(),
        }
    }
    fn from_serialized(_serialized: &crate::route::SerializedRoute) -> Result<Self, RouterError> {
        Ok(Self)
    }
}

pub(crate) fn resolve_deep_link_no_route(
    defaults: &NavigationTransitionDefaults,
    next_sequence_id: &mut u64,
) -> Result<ResolvedNavigationTransition, RouterError> {
    resolve_navigation_transition::<SerializedRoutePlaceholder>(
        NavigationTransitionKind::DeepLink,
        None,
        None,
        None,
        defaults,
        None,
        next_sequence_id,
    )
}

pub fn reduce_navigation_deep_link_stack<R: Route>(
    state: &NavigationState<R>,
    link: &str,
    coordinator_id: &CoordinatorId,
    guards: &[&dyn NavigationGuard<R>],
    defaults: &NavigationTransitionDefaults,
    next_sequence_id: &mut u64,
    next_screen_id: &mut u64,
) -> Result<(NavigationReduction<R>, ReconstructedStack<R>), CoordinatorError> {
    reduce_navigation_deep_link_stack_with_limits(
        state,
        link,
        coordinator_id,
        guards,
        defaults,
        next_sequence_id,
        next_screen_id,
        DEFAULT_MAX_GUARD_REDIRECTS,
        DEFAULT_MAX_DEEP_LINK_STACK_DEPTH,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn reduce_navigation_deep_link_stack_with_limits<R: Route>(
    state: &NavigationState<R>,
    link: &str,
    coordinator_id: &CoordinatorId,
    guards: &[&dyn NavigationGuard<R>],
    defaults: &NavigationTransitionDefaults,
    next_sequence_id: &mut u64,
    next_screen_id: &mut u64,
    max_redirects: u32,
    max_depth: u32,
) -> Result<(NavigationReduction<R>, ReconstructedStack<R>), CoordinatorError> {
    let destination = parse_deep_link::<R>(link)?;
    let stack = evaluate_stack_guards(
        coordinator_id,
        destination,
        state,
        guards,
        max_redirects,
        max_depth,
    )?;
    let reduction = reduce_navigation_deep_link(
        state,
        NavigationEvent::ReplaceStack {
            routes: stack.routes.clone(),
        },
        defaults,
        next_sequence_id,
    )?;
    let reconstructed = assign_screen_ids(stack.routes, next_screen_id)?;
    Ok((reduction, reconstructed))
}
