use serde::{Deserialize, Serialize};

use crate::error::RouterError;
use crate::event::NavigationEvent;
use crate::reducer::reduce_navigation;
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
    derive(uniffi::Enum)
)]
#[cfg_attr(all(feature = "wasm", target_arch = "wasm32"), derive(tsify::Tsify))]
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum CoordinatorStatus {
    #[default]
    Active,
    Finished,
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
    pub status: CoordinatorStatus,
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
    #[error("coordinator is not active: {coordinator_id}")]
    CoordinatorNotActive { coordinator_id: String },
    #[error("cannot finish root coordinator: {coordinator_id}")]
    CannotFinishRoot { coordinator_id: String },
    #[error("route was not handled by coordinator '{coordinator_id}' or any ancestor")]
    UnhandledRoute { coordinator_id: String },
    #[error("router error: {error}")]
    Router {
        #[from]
        error: RouterError,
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RouteDispatchDecision<R> {
    Proceed(R),
}

pub trait RouteInterceptor<R> {
    fn before_route(
        &mut self,
        target_coordinator: &CoordinatorId,
        route: R,
        state: &NavigationState<R>,
    ) -> Result<RouteDispatchDecision<R>, CoordinatorError>;
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct PassThroughInterceptor;

impl<R> RouteInterceptor<R> for PassThroughInterceptor {
    fn before_route(
        &mut self,
        _target_coordinator: &CoordinatorId,
        route: R,
        _state: &NavigationState<R>,
    ) -> Result<RouteDispatchDecision<R>, CoordinatorError> {
        Ok(RouteDispatchDecision::Proceed(route))
    }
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

#[derive(Debug, Clone, PartialEq, Eq)]
struct CoordinatorNode {
    id: CoordinatorId,
    parent_id: Option<CoordinatorId>,
    status: CoordinatorStatus,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoordinatorTree<R> {
    navigation: NavigationState<R>,
    root_id: CoordinatorId,
    nodes: Vec<CoordinatorNode>,
}

impl<R> CoordinatorTree<R> {
    pub fn new(
        root_id: CoordinatorId,
        initial_navigation: NavigationState<R>,
    ) -> Result<Self, CoordinatorError> {
        if !root_id.is_valid() {
            return Err(CoordinatorError::EmptyCoordinatorId);
        }
        initial_navigation.validate()?;
        Ok(Self {
            navigation: initial_navigation,
            root_id: root_id.clone(),
            nodes: vec![CoordinatorNode {
                id: root_id,
                parent_id: None,
                status: CoordinatorStatus::Active,
            }],
        })
    }

    pub fn root_id(&self) -> &CoordinatorId {
        &self.root_id
    }

    pub fn navigation(&self) -> &NavigationState<R> {
        &self.navigation
    }

    pub fn coordinators(&self) -> Vec<CoordinatorInfo> {
        self.nodes.iter().map(Self::node_to_info).collect()
    }

    pub fn active_coordinators(&self) -> Vec<CoordinatorInfo> {
        self.nodes
            .iter()
            .filter(|node| node.status == CoordinatorStatus::Active)
            .map(Self::node_to_info)
            .collect()
    }

    pub fn coordinator(&self, id: &CoordinatorId) -> Option<CoordinatorInfo> {
        self.find_node(id).map(Self::node_to_info)
    }

    pub fn parent_of(&self, id: &CoordinatorId) -> Option<&CoordinatorId> {
        self.find_node(id).and_then(|node| node.parent_id.as_ref())
    }

    pub fn children_of(&self, parent_id: &CoordinatorId) -> Vec<CoordinatorInfo> {
        self.nodes
            .iter()
            .filter(|node| node.parent_id.as_ref() == Some(parent_id))
            .map(Self::node_to_info)
            .collect()
    }

    fn find_node(&self, id: &CoordinatorId) -> Option<&CoordinatorNode> {
        self.nodes.iter().find(|node| node.id == *id)
    }

    fn ensure_active(&self, id: &CoordinatorId) -> Result<(), CoordinatorError> {
        match self.find_node(id) {
            Some(node) if node.status == CoordinatorStatus::Active => Ok(()),
            Some(_) => Err(CoordinatorError::CoordinatorNotActive {
                coordinator_id: id.value.clone(),
            }),
            None => Err(CoordinatorError::UnknownCoordinator {
                coordinator_id: id.value.clone(),
            }),
        }
    }

    fn node_to_info(node: &CoordinatorNode) -> CoordinatorInfo {
        CoordinatorInfo {
            id: node.id.clone(),
            parent_id: node.parent_id.clone(),
            status: node.status,
        }
    }

    fn collect_active_descendants(&self, id: &CoordinatorId, out: &mut Vec<CoordinatorId>) {
        for node in &self.nodes {
            if node.parent_id.as_ref() == Some(id) && node.status == CoordinatorStatus::Active {
                self.collect_active_descendants(&node.id, out);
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
    ) -> Result<CoordinatorOutcome, CoordinatorError> {
        self.ensure_active(parent_id)?;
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
        self.nodes.push(CoordinatorNode {
            id: child_id.clone(),
            parent_id: Some(parent_id.clone()),
            status: CoordinatorStatus::Active,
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
        self.ensure_active(coordinator_id)?;
        if *coordinator_id == self.root_id {
            return Err(CoordinatorError::CannotFinishRoot {
                coordinator_id: coordinator_id.value.clone(),
            });
        }
        let mut finished_children = Vec::new();
        self.collect_active_descendants(coordinator_id, &mut finished_children);
        let parent_id = self.parent_of(coordinator_id).cloned();
        let mut candidate = self.navigation.clone();
        Self::apply_events(&mut candidate, cleanup_events)?;
        if let Some(parent_id) = parent_id {
            let follow_up =
                handler.on_child_finished(&parent_id, coordinator_id, &reason, &candidate)?;
            Self::apply_events(&mut candidate, follow_up)?;
        }
        self.navigation = candidate;
        for node in &mut self.nodes {
            if node.id == *coordinator_id || finished_children.contains(&node.id) {
                node.status = CoordinatorStatus::Finished;
            }
        }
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
        self.route_with_interceptor(coordinator_id, route, handler, &mut PassThroughInterceptor)
    }

    pub fn route_with_interceptor(
        &mut self,
        coordinator_id: &CoordinatorId,
        route: R,
        handler: &mut impl CoordinatorHandler<R>,
        interceptor: &mut impl RouteInterceptor<R>,
    ) -> Result<CoordinatorOutcome, CoordinatorError> {
        self.ensure_active(coordinator_id)?;
        let decision = interceptor.before_route(coordinator_id, route, &self.navigation)?;
        let RouteDispatchDecision::Proceed(route) = decision;
        let mut current_id = coordinator_id.clone();
        loop {
            let action = handler.handle_route(&current_id, &route, &self.navigation)?;
            match action {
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
                CoordinatorAction::Navigate(events) => {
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
                CoordinatorAction::NoOp => {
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
                CoordinatorAction::StartChild { child_id, events } => {
                    if !child_id.is_valid() {
                        return Err(CoordinatorError::EmptyCoordinatorId);
                    }
                    if self.nodes.iter().any(|node| node.id == child_id) {
                        return Err(CoordinatorError::DuplicateCoordinatorId {
                            coordinator_id: child_id.value.clone(),
                        });
                    }
                    let mut candidate = self.navigation.clone();
                    Self::apply_events(&mut candidate, events)?;
                    let follow_up = handler.on_child_started(&current_id, &child_id, &candidate)?;
                    Self::apply_events(&mut candidate, follow_up)?;
                    self.nodes.push(CoordinatorNode {
                        id: child_id.clone(),
                        parent_id: Some(current_id.clone()),
                        status: CoordinatorStatus::Active,
                    });
                    self.navigation = candidate;
                    return Ok(CoordinatorOutcome::Started {
                        coordinator_id: child_id,
                        parent_id: Some(current_id),
                    });
                }
                CoordinatorAction::Finish { reason, events } => {
                    return self.finish(&current_id, reason, events, handler);
                }
            }
        }
    }
}
