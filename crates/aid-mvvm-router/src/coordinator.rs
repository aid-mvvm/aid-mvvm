use serde::{Deserialize, Serialize};

use crate::deep_link::{DeepLinkError, parse_deep_link};
use crate::error::RouterError;
use crate::event::NavigationEvent;
use crate::guard::{DEFAULT_MAX_GUARD_REDIRECTS, GuardError, NavigationGuard, evaluate_guards};
use crate::reducer::reduce_navigation;
use crate::route::Route;
use crate::state::NavigationState;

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

impl<R: Clone> CoordinatorTree<R> {
    fn apply_events(
        candidate: &mut NavigationState<R>,
        events: Vec<NavigationEvent<R>>,
    ) -> Result<(), CoordinatorError> {
        for event in events {
            *candidate = reduce_navigation(candidate, event)?;
        }
        Ok(())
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
        let next = reduce_navigation(&self.navigation, event)?;
        self.navigation = next;
        Ok(&self.navigation)
    }

    pub fn start_child(
        &mut self,
        parent_id: &CoordinatorId,
        child_id: CoordinatorId,
        initial_events: Vec<NavigationEvent<R>>,
        handler: &mut impl CoordinatorHandler<R>,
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
        Self::apply_events(&mut candidate, initial_events)?;
        let follow_up = handler.on_child_started(parent_id, &child_id, &candidate)?;
        Self::apply_events(&mut candidate, follow_up)?;
        self.nodes.push(CoordinatorInfo {
            id: child_id.clone(),
            parent_id: Some(parent_id.clone()),
        });
        self.navigation = candidate;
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
        Self::apply_events(&mut candidate, cleanup_events)?;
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
            Self::apply_events(&mut candidate, follow_up)?;
        }
        if let Some(parent_id) = parent_id {
            let follow_up =
                handler.on_child_finished(&parent_id, coordinator_id, &reason, &candidate)?;
            Self::apply_events(&mut candidate, follow_up)?;
        }
        self.navigation = candidate;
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
                    Self::apply_events(&mut candidate, events)?;
                    self.navigation = candidate;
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
        self.route_guarded(coordinator_id, route, handler, guards)
    }
}
