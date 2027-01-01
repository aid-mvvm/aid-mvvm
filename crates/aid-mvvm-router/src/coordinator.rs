use serde::{Deserialize, Serialize};

use crate::deep_link::{
    DEFAULT_MAX_DEEP_LINK_STACK_DEPTH, DeepLinkError, ReconstructedStack, assign_screen_ids,
    parse_deep_link,
};
use crate::error::RouterError;
use crate::event::{NavigationCommand, NavigationEvent};
use crate::guard::{
    DEFAULT_MAX_GUARD_REDIRECTS, GuardError, NavigationGuard, evaluate_guards,
    evaluate_stack_guards,
};
use crate::route::Route;
use crate::state::NavigationState;
use crate::transition::{
    NavigationTransition, NavigationTransitionDefaults, ResolvedNavigationTransition,
};
use crate::transition_resolve::{
    reduce_navigation_command, reduce_navigation_event_without_route_defaults,
    resolve_deep_link_no_route,
};

#[cfg_attr(
    all(feature = "uniffi", not(target_arch = "wasm32")),
    derive(uniffi::Record)
)]
#[cfg_attr(all(feature = "wasm", target_arch = "wasm32"), derive(tsify::Tsify))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct CoordinatorId {
    pub value: String,
}

impl CoordinatorId {
    pub fn new(value: impl Into<String>) -> Result<Self, CoordinatorError> {
        let value = value.into();
        if value.trim().is_empty() {
            return Err(CoordinatorError::EmptyCoordinatorId);
        }
        Ok(Self { value })
    }

    pub fn as_str(&self) -> &str {
        &self.value
    }

    pub fn is_valid(&self) -> bool {
        !self.value.trim().is_empty()
    }
}

#[cfg_attr(
    all(feature = "uniffi", not(target_arch = "wasm32")),
    derive(uniffi::Record)
)]
#[cfg_attr(all(feature = "wasm", target_arch = "wasm32"), derive(tsify::Tsify))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CoordinatorInfo {
    pub id: CoordinatorId,
    pub parent_id: Option<CoordinatorId>,
}

#[cfg_attr(
    all(feature = "uniffi", not(target_arch = "wasm32")),
    derive(uniffi::Enum)
)]
#[cfg_attr(all(feature = "wasm", target_arch = "wasm32"), derive(tsify::Tsify))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum CoordinatorFinishReason {
    Completed,
    Cancelled,
    /// Only produced by `CoordinatorTree` when cascading a finish to
    /// descendants. Callers must not supply this reason to `finish`.
    ParentFinished,
}

#[cfg_attr(
    all(feature = "uniffi", not(target_arch = "wasm32")),
    derive(uniffi::Enum)
)]
#[cfg_attr(all(feature = "wasm", target_arch = "wasm32"), derive(tsify::Tsify))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum CoordinatorOutcome {
    Started {
        coordinator_id: CoordinatorId,
        parent_id: Option<CoordinatorId>,
    },
    Handled {
        handled_by: CoordinatorId,
        forwarded_from: Option<CoordinatorId>,
    },
    Finished {
        coordinator_id: CoordinatorId,
        reason: CoordinatorFinishReason,
        finished_children: Vec<CoordinatorId>,
    },
}

#[cfg_attr(
    all(feature = "uniffi", not(target_arch = "wasm32")),
    derive(uniffi::Error)
)]
#[cfg_attr(all(feature = "wasm", target_arch = "wasm32"), derive(tsify::Tsify))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum CoordinatorError {
    #[error("coordinator id must not be empty")]
    EmptyCoordinatorId,
    #[error("duplicate coordinator id: {coordinator_id}")]
    DuplicateCoordinatorId { coordinator_id: String },
    #[error("unknown coordinator id: {coordinator_id}")]
    UnknownCoordinator { coordinator_id: String },
    #[error("parent finished reason is reserved for cascaded descendants")]
    ReservedFinishReason,
    #[error("invalid coordinator tree: {message}")]
    InvalidCoordinatorTree { message: String },
    #[error("cannot finish root coordinator: {coordinator_id}")]
    CannotFinishRoot { coordinator_id: String },
    #[error("route was not handled by coordinator '{coordinator_id}' or any ancestor")]
    UnhandledRoute { coordinator_id: String },
    #[error("router error: {error}")]
    Router {
        #[from]
        error: RouterError,
    },
    #[error("guard error: {error}")]
    Guard {
        #[from]
        error: GuardError,
    },
    #[error("deep link error: {error}")]
    DeepLink {
        #[from]
        error: DeepLinkError,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CoordinatorAction<R> {
    Navigate(Vec<NavigationEvent<R>>),
    NoOp,
    StartChild {
        child_id: CoordinatorId,
        events: Vec<NavigationEvent<R>>,
    },
    Finish {
        reason: CoordinatorFinishReason,
        events: Vec<NavigationEvent<R>>,
    },
    ForwardToParent,
}

pub trait CoordinatorHandler<R> {
    fn handle_route(
        &mut self,
        coordinator_id: &CoordinatorId,
        route: &R,
        state: &NavigationState<R>,
    ) -> Result<CoordinatorAction<R>, CoordinatorError>;

    fn on_child_started(
        &mut self,
        _parent_id: &CoordinatorId,
        _child_id: &CoordinatorId,
        _state: &NavigationState<R>,
    ) -> Result<Vec<NavigationEvent<R>>, CoordinatorError> {
        Ok(Vec::new())
    }

    fn on_child_finished(
        &mut self,
        _parent_id: &CoordinatorId,
        _child_id: &CoordinatorId,
        _reason: &CoordinatorFinishReason,
        _state: &NavigationState<R>,
    ) -> Result<Vec<NavigationEvent<R>>, CoordinatorError> {
        Ok(Vec::new())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "CoordinatorTreeRepr<R>")]
pub struct CoordinatorTree<R> {
    navigation: NavigationState<R>,
    root_id: CoordinatorId,
    nodes: Vec<CoordinatorInfo>,
    #[serde(skip)]
    transition_defaults: NavigationTransitionDefaults,
    #[serde(skip)]
    next_transition_sequence_id: u64,
    #[serde(skip)]
    next_screen_id: u64,
    #[serde(skip)]
    last_transition: Option<ResolvedNavigationTransition>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct CoordinatorTreeRepr<R> {
    navigation: NavigationState<R>,
    root_id: CoordinatorId,
    nodes: Vec<CoordinatorInfo>,
}

impl<R> TryFrom<CoordinatorTreeRepr<R>> for CoordinatorTree<R> {
    type Error = CoordinatorError;

    fn try_from(repr: CoordinatorTreeRepr<R>) -> Result<Self, Self::Error> {
        let tree = Self {
            navigation: repr.navigation,
            root_id: repr.root_id,
            nodes: repr.nodes,
            transition_defaults: NavigationTransitionDefaults::default(),
            next_transition_sequence_id: 1,
            next_screen_id: 1,
            last_transition: None,
        };
        tree.validate()?;
        Ok(tree)
    }
}

impl<R> CoordinatorTree<R> {
    pub fn new(
        root_id: CoordinatorId,
        initial_navigation: NavigationState<R>,
    ) -> Result<Self, CoordinatorError> {
        let tree = Self {
            navigation: initial_navigation,
            root_id: root_id.clone(),
            nodes: vec![CoordinatorInfo {
                id: root_id,
                parent_id: None,
            }],
            transition_defaults: NavigationTransitionDefaults::default(),
            next_transition_sequence_id: 1,
            next_screen_id: 1,
            last_transition: None,
        };
        tree.validate()?;
        Ok(tree)
    }

    pub fn validate(&self) -> Result<(), CoordinatorError> {
        self.navigation.validate()?;
        for node in &self.nodes {
            if !node.id.is_valid() {
                return Err(CoordinatorError::EmptyCoordinatorId);
            }
        }
        for (index, node) in self.nodes.iter().enumerate() {
            for other in &self.nodes[index + 1..] {
                if other.id == node.id {
                    return Err(CoordinatorError::DuplicateCoordinatorId {
                        coordinator_id: node.id.value.clone(),
                    });
                }
            }
        }
        let roots: Vec<&CoordinatorInfo> = self
            .nodes
            .iter()
            .filter(|node| node.parent_id.is_none())
            .collect();
        if roots.len() != 1 {
            return Err(CoordinatorError::InvalidCoordinatorTree {
                message: format!(
                    "expected exactly one root coordinator, found {}",
                    roots.len()
                ),
            });
        }
        if let Some(root) = roots.first()
            && root.id != self.root_id
        {
            return Err(CoordinatorError::InvalidCoordinatorTree {
                message: format!(
                    "root coordinator id {} does not match root_id {}",
                    root.id.as_str(),
                    self.root_id.as_str()
                ),
            });
        }
        for node in &self.nodes {
            if let Some(parent_id) = &node.parent_id
                && !self
                    .nodes
                    .iter()
                    .any(|candidate| &candidate.id == parent_id)
            {
                return Err(CoordinatorError::InvalidCoordinatorTree {
                    message: format!(
                        "coordinator {} has missing parent {}",
                        node.id.as_str(),
                        parent_id.as_str()
                    ),
                });
            }
        }
        for node in &self.nodes {
            let mut current_id = node.id.clone();
            let mut steps = 0usize;
            loop {
                steps += 1;
                if steps > self.nodes.len() {
                    return Err(CoordinatorError::InvalidCoordinatorTree {
                        message: format!(
                            "cycle detected in coordinator tree at {}",
                            node.id.as_str()
                        ),
                    });
                }
                let parent_id = self
                    .nodes
                    .iter()
                    .find(|candidate| candidate.id == current_id)
                    .and_then(|candidate| candidate.parent_id.clone());
                match parent_id {
                    Some(parent_id) => current_id = parent_id,
                    None => break,
                }
            }
        }
        Ok(())
    }

    pub fn root_id(&self) -> &CoordinatorId {
        &self.root_id
    }

    pub fn last_transition(&self) -> Option<&ResolvedNavigationTransition> {
        self.last_transition.as_ref()
    }

    pub fn transition_defaults(&self) -> &NavigationTransitionDefaults {
        &self.transition_defaults
    }

    pub fn set_transition_defaults(
        &mut self,
        defaults: NavigationTransitionDefaults,
    ) -> Result<(), CoordinatorError> {
        defaults.validate()?;
        self.transition_defaults = defaults;
        Ok(())
    }

    pub fn navigation(&self) -> &NavigationState<R> {
        &self.navigation
    }

    pub fn coordinators(&self) -> Vec<CoordinatorInfo> {
        self.nodes.clone()
    }

    pub fn coordinator(&self, id: &CoordinatorId) -> Option<CoordinatorInfo> {
        self.find_node(id).cloned()
    }

    pub fn parent_of(&self, id: &CoordinatorId) -> Option<&CoordinatorId> {
        self.find_node(id).and_then(|node| node.parent_id.as_ref())
    }

    pub fn children_of(&self, parent_id: &CoordinatorId) -> Vec<CoordinatorInfo> {
        self.nodes
            .iter()
            .filter(|node| node.parent_id.as_ref() == Some(parent_id))
            .cloned()
            .collect()
    }

    fn find_node(&self, id: &CoordinatorId) -> Option<&CoordinatorInfo> {
        self.nodes.iter().find(|node| node.id == *id)
    }

    fn ensure_exists(&self, id: &CoordinatorId) -> Result<(), CoordinatorError> {
        match self.find_node(id) {
            Some(_) => Ok(()),
            None => Err(CoordinatorError::UnknownCoordinator {
                coordinator_id: id.value.clone(),
            }),
        }
    }

    fn collect_descendants(&self, id: &CoordinatorId, out: &mut Vec<CoordinatorId>) {
        for node in &self.nodes {
            if node.parent_id.as_ref() == Some(id) {
                self.collect_descendants(&node.id, out);
                out.push(node.id.clone());
            }
        }
    }
}

impl<R: Clone + PartialEq> CoordinatorTree<R> {
    fn apply_events_tracked(
        candidate: &mut NavigationState<R>,
        events: Vec<NavigationEvent<R>>,
        defaults: &NavigationTransitionDefaults,
        next_sequence_id: &mut u64,
        last_transition: &mut Option<ResolvedNavigationTransition>,
    ) -> Result<(), CoordinatorError> {
        for event in events {
            let reduction = reduce_navigation_event_without_route_defaults(
                candidate,
                event,
                defaults,
                next_sequence_id,
            )?;
            if let Some(resolved) = reduction.transition {
                *last_transition = Some(resolved);
            }
            *candidate = reduction.state;
        }
        Ok(())
    }

    fn commit_tracked(
        &mut self,
        candidate: NavigationState<R>,
        next_sequence_id: u64,
        last_transition: Option<ResolvedNavigationTransition>,
    ) {
        self.navigation = candidate;
        self.next_transition_sequence_id = next_sequence_id;
        if last_transition.is_some() {
            self.last_transition = last_transition;
        }
    }

    /// Applies a navigation event directly to the navigation state.
    ///
    /// This does not finish coordinators by itself. For example, when a
    /// platform Back event dismisses the screen of a child flow, the app
    /// must finish that child explicitly with `finish` (or a `Finish`
    /// action).
    pub fn apply_event(
        &mut self,
        event: NavigationEvent<R>,
    ) -> Result<&NavigationState<R>, CoordinatorError> {
        let reduction = reduce_navigation_event_without_route_defaults(
            &self.navigation,
            event,
            &self.transition_defaults,
            &mut self.next_transition_sequence_id,
        )?;
        if let Some(resolved) = reduction.transition {
            self.last_transition = Some(resolved);
        }
        self.navigation = reduction.state;
        Ok(&self.navigation)
    }

    pub fn start_child(
        &mut self,
        parent_id: &CoordinatorId,
        child_id: CoordinatorId,
        initial_events: Vec<NavigationEvent<R>>,
        handler: &mut impl CoordinatorHandler<R>,
    ) -> Result<CoordinatorOutcome, CoordinatorError> {
        self.start_child_dyn(parent_id, child_id, initial_events, handler)
    }

    fn start_child_dyn(
        &mut self,
        parent_id: &CoordinatorId,
        child_id: CoordinatorId,
        initial_events: Vec<NavigationEvent<R>>,
        handler: &mut dyn CoordinatorHandler<R>,
    ) -> Result<CoordinatorOutcome, CoordinatorError> {
        self.ensure_exists(parent_id)?;
        if !child_id.is_valid() {
            return Err(CoordinatorError::EmptyCoordinatorId);
        }
        if self.nodes.iter().any(|node| node.id == child_id) {
            return Err(CoordinatorError::DuplicateCoordinatorId {
                coordinator_id: child_id.value.clone(),
            });
        }
        let mut candidate = self.navigation.clone();
        let mut next_sequence_id = self.next_transition_sequence_id;
        let mut last_transition = None;
        Self::apply_events_tracked(
            &mut candidate,
            initial_events,
            &self.transition_defaults,
            &mut next_sequence_id,
            &mut last_transition,
        )?;
        let follow_up = handler.on_child_started(parent_id, &child_id, &candidate)?;
        Self::apply_events_tracked(
            &mut candidate,
            follow_up,
            &self.transition_defaults,
            &mut next_sequence_id,
            &mut last_transition,
        )?;
        self.nodes.push(CoordinatorInfo {
            id: child_id.clone(),
            parent_id: Some(parent_id.clone()),
        });
        self.commit_tracked(candidate, next_sequence_id, last_transition);
        Ok(CoordinatorOutcome::Started {
            coordinator_id: child_id,
            parent_id: Some(parent_id.clone()),
        })
    }

    pub fn finish(
        &mut self,
        coordinator_id: &CoordinatorId,
        reason: CoordinatorFinishReason,
        cleanup_events: Vec<NavigationEvent<R>>,
        handler: &mut impl CoordinatorHandler<R>,
    ) -> Result<CoordinatorOutcome, CoordinatorError> {
        self.finish_dyn(coordinator_id, reason, cleanup_events, handler)
    }

    fn finish_dyn(
        &mut self,
        coordinator_id: &CoordinatorId,
        reason: CoordinatorFinishReason,
        cleanup_events: Vec<NavigationEvent<R>>,
        handler: &mut dyn CoordinatorHandler<R>,
    ) -> Result<CoordinatorOutcome, CoordinatorError> {
        if reason == CoordinatorFinishReason::ParentFinished {
            return Err(CoordinatorError::ReservedFinishReason);
        }
        self.ensure_exists(coordinator_id)?;
        if *coordinator_id == self.root_id {
            return Err(CoordinatorError::CannotFinishRoot {
                coordinator_id: coordinator_id.value.clone(),
            });
        }
        let mut finished_children = Vec::new();
        self.collect_descendants(coordinator_id, &mut finished_children);
        let parent_id = self.parent_of(coordinator_id).cloned();
        let mut candidate = self.navigation.clone();
        let mut next_sequence_id = self.next_transition_sequence_id;
        let mut last_transition = None;
        Self::apply_events_tracked(
            &mut candidate,
            cleanup_events,
            &self.transition_defaults,
            &mut next_sequence_id,
            &mut last_transition,
        )?;
        for descendant_id in &finished_children {
            let descendant_parent_id = match self.parent_of(descendant_id).cloned() {
                Some(parent_id) => parent_id,
                None => {
                    return Err(CoordinatorError::InvalidCoordinatorTree {
                        message: format!(
                            "coordinator {} has missing parent",
                            descendant_id.as_str()
                        ),
                    });
                }
            };
            let follow_up = handler.on_child_finished(
                &descendant_parent_id,
                descendant_id,
                &CoordinatorFinishReason::ParentFinished,
                &candidate,
            )?;
            Self::apply_events_tracked(
                &mut candidate,
                follow_up,
                &self.transition_defaults,
                &mut next_sequence_id,
                &mut last_transition,
            )?;
        }
        if let Some(parent_id) = parent_id {
            let follow_up =
                handler.on_child_finished(&parent_id, coordinator_id, &reason, &candidate)?;
            Self::apply_events_tracked(
                &mut candidate,
                follow_up,
                &self.transition_defaults,
                &mut next_sequence_id,
                &mut last_transition,
            )?;
        }
        self.commit_tracked(candidate, next_sequence_id, last_transition);
        self.nodes
            .retain(|node| node.id != *coordinator_id && !finished_children.contains(&node.id));
        Ok(CoordinatorOutcome::Finished {
            coordinator_id: coordinator_id.clone(),
            reason,
            finished_children,
        })
    }

    pub fn route(
        &mut self,
        coordinator_id: &CoordinatorId,
        route: R,
        handler: &mut impl CoordinatorHandler<R>,
    ) -> Result<CoordinatorOutcome, CoordinatorError> {
        self.ensure_exists(coordinator_id)?;
        let mut current_id = coordinator_id.clone();
        loop {
            let action = handler.handle_route(&current_id, &route, &self.navigation)?;
            match action {
                CoordinatorAction::Navigate(_) | CoordinatorAction::NoOp => {
                    let events = if let CoordinatorAction::Navigate(events) = action {
                        events
                    } else {
                        Vec::new()
                    };
                    let mut candidate = self.navigation.clone();
                    let mut next_sequence_id = self.next_transition_sequence_id;
                    let mut last_transition = None;
                    Self::apply_events_tracked(
                        &mut candidate,
                        events,
                        &self.transition_defaults,
                        &mut next_sequence_id,
                        &mut last_transition,
                    )?;
                    self.commit_tracked(candidate, next_sequence_id, last_transition);
                    let forwarded_from = if current_id == *coordinator_id {
                        None
                    } else {
                        Some(coordinator_id.clone())
                    };
                    return Ok(CoordinatorOutcome::Handled {
                        handled_by: current_id,
                        forwarded_from,
                    });
                }
                CoordinatorAction::ForwardToParent => match self.parent_of(&current_id).cloned() {
                    Some(parent_id) => {
                        current_id = parent_id;
                    }
                    None => {
                        return Err(CoordinatorError::UnhandledRoute {
                            coordinator_id: coordinator_id.value.clone(),
                        });
                    }
                },
                CoordinatorAction::StartChild { child_id, events } => {
                    return self.start_child(&current_id, child_id, events, handler);
                }
                CoordinatorAction::Finish { reason, events } => {
                    return self.finish(&current_id, reason, events, handler);
                }
            }
        }
    }
}

impl<R: Route> CoordinatorTree<R> {
    pub fn apply_command(
        &mut self,
        command: NavigationCommand<R>,
    ) -> Result<Option<ResolvedNavigationTransition>, CoordinatorError> {
        let reduction = reduce_navigation_command(
            &self.navigation,
            command,
            &self.transition_defaults,
            &mut self.next_transition_sequence_id,
        )?;
        let resolved = reduction.transition;
        if let Some(resolved_ref) = &resolved {
            self.last_transition = Some(resolved_ref.clone());
        }
        self.navigation = reduction.state;
        Ok(resolved)
    }

    fn apply_routed_events(
        &mut self,
        current_id: &CoordinatorId,
        target_id: &CoordinatorId,
        events: Vec<NavigationEvent<R>>,
        transition: Option<NavigationTransition>,
    ) -> Result<CoordinatorOutcome, CoordinatorError> {
        let mut candidate = self.navigation.clone();
        let mut next_sequence_id = self.next_transition_sequence_id;
        let mut last_transition = None;
        let len = events.len();
        for (index, event) in events.into_iter().enumerate() {
            let override_transition = if index + 1 == len {
                transition.as_ref()
            } else {
                None
            };
            let command = match override_transition {
                Some(t) => NavigationCommand::with_transition(event, t.clone()),
                None => NavigationCommand::new(event),
            };
            let reduction = reduce_navigation_command(
                &candidate,
                command,
                &self.transition_defaults,
                &mut next_sequence_id,
            )?;
            if let Some(resolved) = reduction.transition {
                last_transition = Some(resolved);
            }
            candidate = reduction.state;
        }
        self.commit_tracked(candidate, next_sequence_id, last_transition);
        let forwarded_from = if current_id == target_id {
            None
        } else {
            Some(target_id.clone())
        };
        Ok(CoordinatorOutcome::Handled {
            handled_by: current_id.clone(),
            forwarded_from,
        })
    }

    pub fn route_with_transition(
        &mut self,
        target_id: &CoordinatorId,
        route: R,
        handler: &mut dyn CoordinatorHandler<R>,
        transition: Option<NavigationTransition>,
    ) -> Result<CoordinatorOutcome, CoordinatorError> {
        self.ensure_exists(target_id)?;
        let mut current_id = target_id.clone();
        loop {
            let action = handler.handle_route(&current_id, &route, &self.navigation)?;
            match action {
                CoordinatorAction::Navigate(events) => {
                    return self.apply_routed_events(&current_id, target_id, events, transition);
                }
                CoordinatorAction::NoOp => {
                    return self.apply_routed_events(
                        &current_id,
                        target_id,
                        Vec::new(),
                        transition,
                    );
                }
                CoordinatorAction::ForwardToParent => match self.parent_of(&current_id).cloned() {
                    Some(parent_id) => {
                        current_id = parent_id;
                    }
                    None => {
                        return Err(CoordinatorError::UnhandledRoute {
                            coordinator_id: target_id.value.clone(),
                        });
                    }
                },
                CoordinatorAction::StartChild { child_id, events } => {
                    return self.start_child_dyn(&current_id, child_id, events, handler);
                }
                CoordinatorAction::Finish { reason, events } => {
                    return self.finish_dyn(&current_id, reason, events, handler);
                }
            }
        }
    }
}

impl<R: Clone + PartialEq> CoordinatorTree<R> {
    pub fn route_guarded(
        &mut self,
        coordinator_id: &CoordinatorId,
        route: R,
        handler: &mut impl CoordinatorHandler<R>,
        guards: &[&dyn NavigationGuard<R>],
    ) -> Result<CoordinatorOutcome, CoordinatorError> {
        self.route_guarded_with_limit(
            coordinator_id,
            route,
            handler,
            guards,
            DEFAULT_MAX_GUARD_REDIRECTS,
        )
    }

    pub fn route_guarded_with_limit(
        &mut self,
        coordinator_id: &CoordinatorId,
        route: R,
        handler: &mut impl CoordinatorHandler<R>,
        guards: &[&dyn NavigationGuard<R>],
        max_redirects: u32,
    ) -> Result<CoordinatorOutcome, CoordinatorError> {
        self.ensure_exists(coordinator_id)?;
        let resolved_route = evaluate_guards(
            coordinator_id,
            route,
            &self.navigation,
            guards,
            max_redirects,
        )?;
        self.route(coordinator_id, resolved_route, handler)
    }
}

impl<R: Route> CoordinatorTree<R> {
    pub fn route_deep_link(
        &mut self,
        coordinator_id: &CoordinatorId,
        link: &str,
        handler: &mut impl CoordinatorHandler<R>,
        guards: &[&dyn NavigationGuard<R>],
    ) -> Result<CoordinatorOutcome, CoordinatorError> {
        self.ensure_exists(coordinator_id)?;
        let route = parse_deep_link::<R>(link)?;
        let before = self.navigation.clone();
        let before_sequence_id = self.next_transition_sequence_id;
        let before_last = self.last_transition.clone();
        let outcome = self.route_guarded(coordinator_id, route, handler, guards)?;
        if self.navigation != before {
            let mut next_sequence_id = before_sequence_id;
            let resolved =
                resolve_deep_link_no_route(&self.transition_defaults, &mut next_sequence_id)?;
            self.next_transition_sequence_id = next_sequence_id;
            self.last_transition = Some(resolved);
        } else {
            self.next_transition_sequence_id = before_sequence_id;
            self.last_transition = before_last;
        }
        Ok(outcome)
    }
}

impl<R: Route> CoordinatorTree<R> {
    pub fn route_deep_link_stack(
        &mut self,
        coordinator_id: &CoordinatorId,
        link: &str,
        guards: &[&dyn NavigationGuard<R>],
    ) -> Result<(CoordinatorOutcome, ReconstructedStack<R>), CoordinatorError> {
        self.route_deep_link_stack_with_limits(
            coordinator_id,
            link,
            guards,
            DEFAULT_MAX_GUARD_REDIRECTS,
            DEFAULT_MAX_DEEP_LINK_STACK_DEPTH,
        )
    }

    pub fn route_deep_link_stack_with_limits(
        &mut self,
        coordinator_id: &CoordinatorId,
        link: &str,
        guards: &[&dyn NavigationGuard<R>],
        max_redirects: u32,
        max_depth: u32,
    ) -> Result<(CoordinatorOutcome, ReconstructedStack<R>), CoordinatorError> {
        self.ensure_exists(coordinator_id)?;
        let route = parse_deep_link::<R>(link)?;
        let stack = evaluate_stack_guards(
            coordinator_id,
            route,
            &self.navigation,
            guards,
            max_redirects,
            max_depth,
        )?;
        let before = self.navigation.clone();
        let before_sequence_id = self.next_transition_sequence_id;
        let before_last = self.last_transition.clone();
        let reduction = reduce_navigation_event_without_route_defaults(
            &self.navigation,
            NavigationEvent::ReplaceStack {
                routes: stack.routes.clone(),
            },
            &self.transition_defaults,
            &mut self.next_transition_sequence_id,
        )?;
        self.navigation = reduction.state;
        if self.navigation != before {
            let mut next_sequence_id = before_sequence_id;
            let resolved =
                resolve_deep_link_no_route(&self.transition_defaults, &mut next_sequence_id)?;
            self.next_transition_sequence_id = next_sequence_id;
            self.last_transition = Some(resolved);
        } else {
            self.next_transition_sequence_id = before_sequence_id;
            self.last_transition = before_last;
        }
        let reconstructed = assign_screen_ids(stack.routes, &mut self.next_screen_id)?;
        Ok((
            CoordinatorOutcome::Handled {
                handled_by: coordinator_id.clone(),
                forwarded_from: None,
            },
            reconstructed,
        ))
    }
}
