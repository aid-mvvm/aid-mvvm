use aid_mvvm_router::{
    CoordinatorAction, CoordinatorError, CoordinatorFinishReason, CoordinatorHandler,
    CoordinatorId, CoordinatorInfo, CoordinatorOutcome, CoordinatorTree, NavigationEvent,
    NavigationState, Route, RouteParam, RouterError, SerializedRoute,
};
use serde::{Deserialize, Serialize, de::DeserializeOwned};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
enum AppRoute {
    Home,
    Feed,
    Settings,
    ItemDetail { id: String },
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
            Self::ItemDetail { id } => SerializedRoute {
                path: "/items".to_string(),
                params: vec![RouteParam {
                    key: "id".to_string(),
                    value: id.clone(),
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
                Ok(Self::ItemDetail { id: id.to_string() })
            }
            _ => Err(RouterError::RouteDeserializationFailed {
                message: format!("unknown route path: {}", serialized.path),
            }),
        }
    }
}

fn coordinator_id(value: &str) -> Result<CoordinatorId, Box<dyn std::error::Error>> {
    Ok(CoordinatorId::new(value)?)
}

fn make_tree() -> Result<CoordinatorTree<AppRoute>, Box<dyn std::error::Error>> {
    Ok(CoordinatorTree::new(
        CoordinatorId::new("root")?,
        NavigationState::with_root(AppRoute::Home),
    )?)
}

fn top(tree: &CoordinatorTree<AppRoute>) -> Result<&AppRoute, Box<dyn std::error::Error>> {
    Ok(tree.navigation().active_stack_top()?)
}

fn stack_routes(
    tree: &CoordinatorTree<AppRoute>,
) -> Result<Vec<AppRoute>, Box<dyn std::error::Error>> {
    Ok(tree.navigation().active_stack()?.routes().to_vec())
}

fn push_action(route: &AppRoute) -> CoordinatorAction<AppRoute> {
    match route {
        AppRoute::Home => CoordinatorAction::NoOp,
        AppRoute::Feed => CoordinatorAction::Navigate(vec![NavigationEvent::Push {
            route: AppRoute::Feed,
        }]),
        AppRoute::Settings => CoordinatorAction::Navigate(vec![NavigationEvent::Push {
            route: AppRoute::Settings,
        }]),
        AppRoute::ItemDetail { id } => CoordinatorAction::Navigate(vec![NavigationEvent::Push {
            route: AppRoute::ItemDetail { id: id.clone() },
        }]),
    }
}

struct NoOpHandler;

impl CoordinatorHandler<AppRoute> for NoOpHandler {
    fn handle_route(
        &mut self,
        _coordinator_id: &CoordinatorId,
        _route: &AppRoute,
        _state: &NavigationState<AppRoute>,
    ) -> Result<CoordinatorAction<AppRoute>, CoordinatorError> {
        Ok(CoordinatorAction::NoOp)
    }
}

struct PushHandler;

impl CoordinatorHandler<AppRoute> for PushHandler {
    fn handle_route(
        &mut self,
        _coordinator_id: &CoordinatorId,
        route: &AppRoute,
        _state: &NavigationState<AppRoute>,
    ) -> Result<CoordinatorAction<AppRoute>, CoordinatorError> {
        Ok(push_action(route))
    }
}

struct ForwardingHandler;

impl CoordinatorHandler<AppRoute> for ForwardingHandler {
    fn handle_route(
        &mut self,
        coordinator_id: &CoordinatorId,
        route: &AppRoute,
        _state: &NavigationState<AppRoute>,
    ) -> Result<CoordinatorAction<AppRoute>, CoordinatorError> {
        if coordinator_id.as_str() == "root" {
            Ok(push_action(route))
        } else {
            Ok(CoordinatorAction::ForwardToParent)
        }
    }
}

struct AlwaysForwardHandler;

impl CoordinatorHandler<AppRoute> for AlwaysForwardHandler {
    fn handle_route(
        &mut self,
        _coordinator_id: &CoordinatorId,
        _route: &AppRoute,
        _state: &NavigationState<AppRoute>,
    ) -> Result<CoordinatorAction<AppRoute>, CoordinatorError> {
        Ok(CoordinatorAction::ForwardToParent)
    }
}

struct ChainStartHandler;

impl CoordinatorHandler<AppRoute> for ChainStartHandler {
    fn handle_route(
        &mut self,
        coordinator_id: &CoordinatorId,
        _route: &AppRoute,
        _state: &NavigationState<AppRoute>,
    ) -> Result<CoordinatorAction<AppRoute>, CoordinatorError> {
        match coordinator_id.as_str() {
            "root" => Ok(CoordinatorAction::StartChild {
                child_id: CoordinatorId::new("child")?,
                events: vec![NavigationEvent::Push {
                    route: AppRoute::Feed,
                }],
            }),
            "child" => Ok(CoordinatorAction::StartChild {
                child_id: CoordinatorId::new("grandchild")?,
                events: vec![NavigationEvent::Push {
                    route: AppRoute::Settings,
                }],
            }),
            _ => Ok(CoordinatorAction::NoOp),
        }
    }
}

struct StartChildHandler;

impl CoordinatorHandler<AppRoute> for StartChildHandler {
    fn handle_route(
        &mut self,
        _coordinator_id: &CoordinatorId,
        _route: &AppRoute,
        _state: &NavigationState<AppRoute>,
    ) -> Result<CoordinatorAction<AppRoute>, CoordinatorError> {
        Ok(CoordinatorAction::StartChild {
            child_id: CoordinatorId::new("child")?,
            events: vec![NavigationEvent::Push {
                route: AppRoute::Feed,
            }],
        })
    }

    fn on_child_started(
        &mut self,
        _parent_id: &CoordinatorId,
        _child_id: &CoordinatorId,
        _state: &NavigationState<AppRoute>,
    ) -> Result<Vec<NavigationEvent<AppRoute>>, CoordinatorError> {
        Ok(vec![NavigationEvent::Push {
            route: AppRoute::Settings,
        }])
    }
}

struct FinishHookHandler;

impl CoordinatorHandler<AppRoute> for FinishHookHandler {
    fn handle_route(
        &mut self,
        _coordinator_id: &CoordinatorId,
        _route: &AppRoute,
        _state: &NavigationState<AppRoute>,
    ) -> Result<CoordinatorAction<AppRoute>, CoordinatorError> {
        Ok(CoordinatorAction::NoOp)
    }

    fn on_child_finished(
        &mut self,
        _parent_id: &CoordinatorId,
        _child_id: &CoordinatorId,
        _reason: &CoordinatorFinishReason,
        _state: &NavigationState<AppRoute>,
    ) -> Result<Vec<NavigationEvent<AppRoute>>, CoordinatorError> {
        Ok(vec![NavigationEvent::Push {
            route: AppRoute::Settings,
        }])
    }
}

struct FinishActionHandler;

impl CoordinatorHandler<AppRoute> for FinishActionHandler {
    fn handle_route(
        &mut self,
        _coordinator_id: &CoordinatorId,
        _route: &AppRoute,
        _state: &NavigationState<AppRoute>,
    ) -> Result<CoordinatorAction<AppRoute>, CoordinatorError> {
        Ok(CoordinatorAction::Finish {
            reason: CoordinatorFinishReason::Cancelled,
            events: vec![NavigationEvent::Pop],
        })
    }

    fn on_child_finished(
        &mut self,
        _parent_id: &CoordinatorId,
        _child_id: &CoordinatorId,
        _reason: &CoordinatorFinishReason,
        _state: &NavigationState<AppRoute>,
    ) -> Result<Vec<NavigationEvent<AppRoute>>, CoordinatorError> {
        Ok(vec![NavigationEvent::Push {
            route: AppRoute::Settings,
        }])
    }
}

struct RecordingFinishHandler {
    calls: Vec<(String, String, CoordinatorFinishReason)>,
}

impl CoordinatorHandler<AppRoute> for RecordingFinishHandler {
    fn handle_route(
        &mut self,
        _coordinator_id: &CoordinatorId,
        _route: &AppRoute,
        _state: &NavigationState<AppRoute>,
    ) -> Result<CoordinatorAction<AppRoute>, CoordinatorError> {
        Ok(CoordinatorAction::NoOp)
    }

    fn on_child_finished(
        &mut self,
        parent_id: &CoordinatorId,
        child_id: &CoordinatorId,
        reason: &CoordinatorFinishReason,
        _state: &NavigationState<AppRoute>,
    ) -> Result<Vec<NavigationEvent<AppRoute>>, CoordinatorError> {
        self.calls.push((
            parent_id.as_str().to_string(),
            child_id.as_str().to_string(),
            *reason,
        ));
        Ok(vec![NavigationEvent::Push {
            route: match child_id.as_str() {
                "c" | "d" => AppRoute::Feed,
                _ => AppRoute::Settings,
            },
        }])
    }
}

struct FailingCascadeHandler;

impl CoordinatorHandler<AppRoute> for FailingCascadeHandler {
    fn handle_route(
        &mut self,
        _coordinator_id: &CoordinatorId,
        _route: &AppRoute,
        _state: &NavigationState<AppRoute>,
    ) -> Result<CoordinatorAction<AppRoute>, CoordinatorError> {
        Ok(CoordinatorAction::NoOp)
    }

    fn on_child_finished(
        &mut self,
        _parent_id: &CoordinatorId,
        child_id: &CoordinatorId,
        _reason: &CoordinatorFinishReason,
        _state: &NavigationState<AppRoute>,
    ) -> Result<Vec<NavigationEvent<AppRoute>>, CoordinatorError> {
        if child_id.as_str() == "a" {
            Err(CoordinatorError::EmptyCoordinatorId)
        } else {
            Ok(vec![NavigationEvent::Push {
                route: AppRoute::Feed,
            }])
        }
    }
}

struct ParentFinishedHandler;

impl CoordinatorHandler<AppRoute> for ParentFinishedHandler {
    fn handle_route(
        &mut self,
        _coordinator_id: &CoordinatorId,
        _route: &AppRoute,
        _state: &NavigationState<AppRoute>,
    ) -> Result<CoordinatorAction<AppRoute>, CoordinatorError> {
        Ok(CoordinatorAction::Finish {
            reason: CoordinatorFinishReason::ParentFinished,
            events: Vec::new(),
        })
    }
}

fn assert_json_round_trip<T>(value: T) -> Result<(), Box<dyn std::error::Error>>
where
    T: Serialize + DeserializeOwned + PartialEq + std::fmt::Debug,
{
    let json = serde_json::to_string(&value)?;
    let restored: T = serde_json::from_str(&json)?;
    assert_eq!(restored, value);
    Ok(())
}

#[test]
fn root_creation() -> Result<(), Box<dyn std::error::Error>> {
    let tree = make_tree()?;
    assert_eq!(tree.root_id().as_str(), "root");
    assert_eq!(tree.coordinators().len(), 1);
    assert_eq!(tree.parent_of(tree.root_id()), None);
    assert!(tree.children_of(tree.root_id()).is_empty());
    assert_eq!(top(&tree)?, &AppRoute::Home);
    Ok(())
}

#[test]
fn empty_root_id_returns_error() -> Result<(), Box<dyn std::error::Error>> {
    let result = CoordinatorTree::new(
        CoordinatorId {
            value: String::new(),
        },
        NavigationState::with_root(AppRoute::Home),
    );
    assert_eq!(result, Err(CoordinatorError::EmptyCoordinatorId));
    Ok(())
}

#[test]
fn invalid_initial_navigation_returns_error() -> Result<(), Box<dyn std::error::Error>> {
    let state: NavigationState<AppRoute> =
        serde_json::from_str(r#"{"root":{"kind":"stack","stack":{"routes":[]}},"modals":[]}"#)?;
    let result = CoordinatorTree::new(CoordinatorId::new("root")?, state);
    assert_eq!(
        result,
        Err(CoordinatorError::Router {
            error: RouterError::EmptyStack
        })
    );
    Ok(())
}

#[test]
fn start_child_and_grandchild_via_start_child() -> Result<(), Box<dyn std::error::Error>> {
    let mut tree = make_tree()?;
    let root = coordinator_id("root")?;
    let child = coordinator_id("child")?;
    let grandchild = coordinator_id("grandchild")?;
    let mut handler = NoOpHandler;
    let outcome = tree.start_child(
        &root,
        child.clone(),
        vec![NavigationEvent::Push {
            route: AppRoute::Feed,
        }],
        &mut handler,
    )?;
    assert_eq!(
        outcome,
        CoordinatorOutcome::Started {
            coordinator_id: child.clone(),
            parent_id: Some(root.clone()),
        }
    );
    let outcome = tree.start_child(
        &child,
        grandchild.clone(),
        vec![NavigationEvent::Push {
            route: AppRoute::Settings,
        }],
        &mut handler,
    )?;
    assert_eq!(
        outcome,
        CoordinatorOutcome::Started {
            coordinator_id: grandchild.clone(),
            parent_id: Some(child.clone()),
        }
    );
    assert_eq!(tree.coordinators().len(), 3);
    assert_eq!(tree.children_of(&root).len(), 1);
    assert_eq!(tree.children_of(&child).len(), 1);
    assert_eq!(tree.parent_of(&grandchild), Some(&child));
    assert_eq!(tree.parent_of(&root), None);
    assert_eq!(top(&tree)?, &AppRoute::Settings);
    Ok(())
}

#[test]
fn start_child_and_grandchild_via_action() -> Result<(), Box<dyn std::error::Error>> {
    let mut tree = make_tree()?;
    let root = coordinator_id("root")?;
    let child = coordinator_id("child")?;
    let grandchild = coordinator_id("grandchild")?;
    let mut handler = ChainStartHandler;
    let outcome = tree.route(&root, AppRoute::Feed, &mut handler)?;
    assert_eq!(
        outcome,
        CoordinatorOutcome::Started {
            coordinator_id: child.clone(),
            parent_id: Some(root.clone()),
        }
    );
    let outcome = tree.route(&child, AppRoute::Feed, &mut handler)?;
    assert_eq!(
        outcome,
        CoordinatorOutcome::Started {
            coordinator_id: grandchild.clone(),
            parent_id: Some(child.clone()),
        }
    );
    assert_eq!(tree.coordinators().len(), 3);
    assert_eq!(tree.children_of(&root).len(), 1);
    assert_eq!(tree.children_of(&child).len(), 1);
    assert_eq!(tree.parent_of(&grandchild), Some(&child));
    assert_eq!(top(&tree)?, &AppRoute::Settings);
    Ok(())
}

#[test]
fn start_child_action_applies_on_child_started_follow_up() -> Result<(), Box<dyn std::error::Error>>
{
    let mut tree = make_tree()?;
    let root = coordinator_id("root")?;
    let mut handler = StartChildHandler;
    let outcome = tree.route(&root, AppRoute::Feed, &mut handler)?;
    assert_eq!(
        outcome,
        CoordinatorOutcome::Started {
            coordinator_id: coordinator_id("child")?,
            parent_id: Some(root.clone()),
        }
    );
    assert_eq!(
        stack_routes(&tree)?,
        vec![AppRoute::Home, AppRoute::Feed, AppRoute::Settings]
    );
    assert_eq!(tree.coordinators().len(), 2);
    Ok(())
}

#[test]
fn start_child_empty_id_returns_error() -> Result<(), Box<dyn std::error::Error>> {
    let mut tree = make_tree()?;
    let root = coordinator_id("root")?;
    let mut handler = NoOpHandler;
    let result = tree.start_child(
        &root,
        CoordinatorId {
            value: String::new(),
        },
        Vec::new(),
        &mut handler,
    );
    assert_eq!(result, Err(CoordinatorError::EmptyCoordinatorId));
    Ok(())
}

#[test]
fn start_child_duplicate_id_returns_error() -> Result<(), Box<dyn std::error::Error>> {
    let mut tree = make_tree()?;
    let root = coordinator_id("root")?;
    let mut handler = NoOpHandler;
    tree.start_child(&root, coordinator_id("child")?, Vec::new(), &mut handler)?;
    let result = tree.start_child(&root, coordinator_id("child")?, Vec::new(), &mut handler);
    assert_eq!(
        result,
        Err(CoordinatorError::DuplicateCoordinatorId {
            coordinator_id: "child".to_string(),
        })
    );
    Ok(())
}

#[test]
fn start_child_unknown_parent_returns_error() -> Result<(), Box<dyn std::error::Error>> {
    let mut tree = make_tree()?;
    let mut handler = NoOpHandler;
    let result = tree.start_child(
        &coordinator_id("missing")?,
        coordinator_id("child")?,
        Vec::new(),
        &mut handler,
    );
    assert_eq!(
        result,
        Err(CoordinatorError::UnknownCoordinator {
            coordinator_id: "missing".to_string(),
        })
    );
    Ok(())
}

#[test]
fn start_child_finished_parent_returns_unknown_coordinator()
-> Result<(), Box<dyn std::error::Error>> {
    let mut tree = make_tree()?;
    let root = coordinator_id("root")?;
    let child = coordinator_id("child")?;
    let mut handler = NoOpHandler;
    tree.start_child(&root, child.clone(), Vec::new(), &mut handler)?;
    tree.finish(
        &child,
        CoordinatorFinishReason::Completed,
        Vec::new(),
        &mut handler,
    )?;
    let result = tree.start_child(
        &child,
        coordinator_id("grandchild")?,
        Vec::new(),
        &mut handler,
    );
    assert_eq!(
        result,
        Err(CoordinatorError::UnknownCoordinator {
            coordinator_id: "child".to_string(),
        })
    );
    Ok(())
}

#[test]
fn start_child_failed_navigation_rolls_back() -> Result<(), Box<dyn std::error::Error>> {
    let mut tree = make_tree()?;
    let root = coordinator_id("root")?;
    let mut handler = NoOpHandler;
    let result = tree.start_child(
        &root,
        coordinator_id("child")?,
        vec![NavigationEvent::Pop],
        &mut handler,
    );
    assert_eq!(
        result,
        Err(CoordinatorError::Router {
            error: RouterError::CannotPopRoot
        })
    );
    assert_eq!(tree.coordinators().len(), 1);
    assert_eq!(top(&tree)?, &AppRoute::Home);
    Ok(())
}

#[test]
fn route_navigate_updates_navigation() -> Result<(), Box<dyn std::error::Error>> {
    let mut tree = make_tree()?;
    let root = coordinator_id("root")?;
    let mut handler = PushHandler;
    let outcome = tree.route(&root, AppRoute::Feed, &mut handler)?;
    assert_eq!(
        outcome,
        CoordinatorOutcome::Handled {
            handled_by: root.clone(),
            forwarded_from: None,
        }
    );
    assert_eq!(top(&tree)?, &AppRoute::Feed);
    Ok(())
}

#[test]
fn route_no_op_leaves_navigation_unchanged() -> Result<(), Box<dyn std::error::Error>> {
    let mut tree = make_tree()?;
    let root = coordinator_id("root")?;
    let mut handler = PushHandler;
    let outcome = tree.route(&root, AppRoute::Home, &mut handler)?;
    assert_eq!(
        outcome,
        CoordinatorOutcome::Handled {
            handled_by: root.clone(),
            forwarded_from: None,
        }
    );
    assert_eq!(stack_routes(&tree)?, vec![AppRoute::Home]);
    Ok(())
}

#[test]
fn apply_event_back_pops() -> Result<(), Box<dyn std::error::Error>> {
    let mut tree = make_tree()?;
    tree.apply_event(NavigationEvent::Push {
        route: AppRoute::Feed,
    })?;
    assert_eq!(top(&tree)?, &AppRoute::Feed);
    tree.apply_event(NavigationEvent::Back)?;
    assert_eq!(top(&tree)?, &AppRoute::Home);
    Ok(())
}

#[test]
fn route_forwards_child_to_parent() -> Result<(), Box<dyn std::error::Error>> {
    let mut tree = make_tree()?;
    let root = coordinator_id("root")?;
    let child = coordinator_id("child")?;
    let mut start_handler = NoOpHandler;
    tree.start_child(&root, child.clone(), Vec::new(), &mut start_handler)?;
    let mut handler = ForwardingHandler;
    let outcome = tree.route(&child, AppRoute::Feed, &mut handler)?;
    assert_eq!(
        outcome,
        CoordinatorOutcome::Handled {
            handled_by: root.clone(),
            forwarded_from: Some(child.clone()),
        }
    );
    assert_eq!(top(&tree)?, &AppRoute::Feed);
    Ok(())
}

#[test]
fn route_forwards_grandchild_to_root() -> Result<(), Box<dyn std::error::Error>> {
    let mut tree = make_tree()?;
    let root = coordinator_id("root")?;
    let child = coordinator_id("child")?;
    let grandchild = coordinator_id("grandchild")?;
    let mut start_handler = NoOpHandler;
    tree.start_child(&root, child.clone(), Vec::new(), &mut start_handler)?;
    tree.start_child(&child, grandchild.clone(), Vec::new(), &mut start_handler)?;
    let mut handler = ForwardingHandler;
    let outcome = tree.route(&grandchild, AppRoute::Feed, &mut handler)?;
    assert_eq!(
        outcome,
        CoordinatorOutcome::Handled {
            handled_by: root.clone(),
            forwarded_from: Some(grandchild.clone()),
        }
    );
    assert_eq!(top(&tree)?, &AppRoute::Feed);
    Ok(())
}

#[test]
fn route_unhandled_when_root_forwards() -> Result<(), Box<dyn std::error::Error>> {
    let mut tree = make_tree()?;
    let root = coordinator_id("root")?;
    let mut handler = AlwaysForwardHandler;
    let result = tree.route(&root, AppRoute::Feed, &mut handler);
    assert_eq!(
        result,
        Err(CoordinatorError::UnhandledRoute {
            coordinator_id: "root".to_string(),
        })
    );
    Ok(())
}

#[test]
fn finish_child_via_finish_applies_on_child_finished_hook() -> Result<(), Box<dyn std::error::Error>>
{
    let mut tree = make_tree()?;
    let root = coordinator_id("root")?;
    let child = coordinator_id("child")?;
    let mut start_handler = NoOpHandler;
    tree.start_child(&root, child.clone(), Vec::new(), &mut start_handler)?;
    tree.apply_event(NavigationEvent::Push {
        route: AppRoute::Feed,
    })?;
    let mut handler = FinishHookHandler;
    let outcome = tree.finish(
        &child,
        CoordinatorFinishReason::Completed,
        vec![NavigationEvent::Pop],
        &mut handler,
    )?;
    assert_eq!(
        outcome,
        CoordinatorOutcome::Finished {
            coordinator_id: child.clone(),
            reason: CoordinatorFinishReason::Completed,
            finished_children: Vec::new(),
        }
    );
    assert_eq!(top(&tree)?, &AppRoute::Settings);
    assert!(tree.coordinator(&child).is_none());
    assert_eq!(tree.coordinators().len(), 1);
    Ok(())
}

#[test]
fn finish_child_via_action() -> Result<(), Box<dyn std::error::Error>> {
    let mut tree = make_tree()?;
    let root = coordinator_id("root")?;
    let child = coordinator_id("child")?;
    let mut start_handler = NoOpHandler;
    tree.start_child(&root, child.clone(), Vec::new(), &mut start_handler)?;
    tree.apply_event(NavigationEvent::Push {
        route: AppRoute::Feed,
    })?;
    let mut handler = FinishActionHandler;
    let outcome = tree.route(&child, AppRoute::Feed, &mut handler)?;
    assert_eq!(
        outcome,
        CoordinatorOutcome::Finished {
            coordinator_id: child.clone(),
            reason: CoordinatorFinishReason::Cancelled,
            finished_children: Vec::new(),
        }
    );
    assert_eq!(top(&tree)?, &AppRoute::Settings);
    assert!(tree.coordinator(&child).is_none());
    Ok(())
}

#[test]
fn finishing_parent_finishes_descendants_post_order() -> Result<(), Box<dyn std::error::Error>> {
    let mut tree = make_tree()?;
    let root = coordinator_id("root")?;
    let a = coordinator_id("a")?;
    let b = coordinator_id("b")?;
    let c = coordinator_id("c")?;
    let mut handler = NoOpHandler;
    tree.start_child(&root, a.clone(), Vec::new(), &mut handler)?;
    tree.start_child(&a, b.clone(), Vec::new(), &mut handler)?;
    tree.start_child(&b, c.clone(), Vec::new(), &mut handler)?;
    let outcome = tree.finish(
        &a,
        CoordinatorFinishReason::Completed,
        Vec::new(),
        &mut handler,
    )?;
    assert_eq!(
        outcome,
        CoordinatorOutcome::Finished {
            coordinator_id: a.clone(),
            reason: CoordinatorFinishReason::Completed,
            finished_children: vec![c.clone(), b.clone()],
        }
    );
    assert_eq!(tree.coordinators().len(), 1);
    Ok(())
}

#[test]
fn finishing_parent_skips_already_finished_descendants() -> Result<(), Box<dyn std::error::Error>> {
    let mut tree = make_tree()?;
    let root = coordinator_id("root")?;
    let a = coordinator_id("a")?;
    let b = coordinator_id("b")?;
    let c = coordinator_id("c")?;
    let mut handler = NoOpHandler;
    tree.start_child(&root, a.clone(), Vec::new(), &mut handler)?;
    tree.start_child(&a, b.clone(), Vec::new(), &mut handler)?;
    tree.start_child(&b, c.clone(), Vec::new(), &mut handler)?;
    tree.finish(
        &b,
        CoordinatorFinishReason::Completed,
        Vec::new(),
        &mut handler,
    )?;
    let outcome = tree.finish(
        &a,
        CoordinatorFinishReason::Completed,
        Vec::new(),
        &mut handler,
    )?;
    assert_eq!(
        outcome,
        CoordinatorOutcome::Finished {
            coordinator_id: a.clone(),
            reason: CoordinatorFinishReason::Completed,
            finished_children: Vec::new(),
        }
    );
    assert_eq!(tree.coordinators().len(), 1);
    Ok(())
}

#[test]
fn finish_root_returns_cannot_finish_root() -> Result<(), Box<dyn std::error::Error>> {
    let mut tree = make_tree()?;
    let root = coordinator_id("root")?;
    let mut handler = NoOpHandler;
    let result = tree.finish(
        &root,
        CoordinatorFinishReason::Completed,
        Vec::new(),
        &mut handler,
    );
    assert_eq!(
        result,
        Err(CoordinatorError::CannotFinishRoot {
            coordinator_id: "root".to_string(),
        })
    );
    Ok(())
}

#[test]
fn finish_already_finished_returns_unknown_coordinator() -> Result<(), Box<dyn std::error::Error>> {
    let mut tree = make_tree()?;
    let root = coordinator_id("root")?;
    let child = coordinator_id("child")?;
    let mut handler = NoOpHandler;
    tree.start_child(&root, child.clone(), Vec::new(), &mut handler)?;
    tree.finish(
        &child,
        CoordinatorFinishReason::Completed,
        Vec::new(),
        &mut handler,
    )?;
    let result = tree.finish(
        &child,
        CoordinatorFinishReason::Completed,
        Vec::new(),
        &mut handler,
    );
    assert_eq!(
        result,
        Err(CoordinatorError::UnknownCoordinator {
            coordinator_id: "child".to_string(),
        })
    );
    Ok(())
}

#[test]
fn route_to_finished_coordinator_returns_unknown_coordinator()
-> Result<(), Box<dyn std::error::Error>> {
    let mut tree = make_tree()?;
    let root = coordinator_id("root")?;
    let child = coordinator_id("child")?;
    let mut finish_handler = NoOpHandler;
    tree.start_child(&root, child.clone(), Vec::new(), &mut finish_handler)?;
    tree.finish(
        &child,
        CoordinatorFinishReason::Completed,
        Vec::new(),
        &mut finish_handler,
    )?;
    let mut handler = PushHandler;
    let result = tree.route(&child, AppRoute::Feed, &mut handler);
    assert_eq!(
        result,
        Err(CoordinatorError::UnknownCoordinator {
            coordinator_id: "child".to_string(),
        })
    );
    Ok(())
}

#[test]
fn finish_failed_cleanup_rolls_back() -> Result<(), Box<dyn std::error::Error>> {
    let mut tree = make_tree()?;
    let root = coordinator_id("root")?;
    let child = coordinator_id("child")?;
    let mut handler = NoOpHandler;
    tree.start_child(&root, child.clone(), Vec::new(), &mut handler)?;
    let result = tree.finish(
        &child,
        CoordinatorFinishReason::Completed,
        vec![NavigationEvent::Pop],
        &mut handler,
    );
    assert_eq!(
        result,
        Err(CoordinatorError::Router {
            error: RouterError::CannotPopRoot
        })
    );
    assert_eq!(
        tree.coordinator(&child).map(|info| info.id),
        Some(child.clone())
    );
    assert_eq!(top(&tree)?, &AppRoute::Home);
    Ok(())
}

#[test]
fn coordinator_boundary_types_json_round_trip() -> Result<(), Box<dyn std::error::Error>> {
    assert_json_round_trip(CoordinatorId::new("root")?)?;
    assert_json_round_trip(CoordinatorInfo {
        id: CoordinatorId::new("child")?,
        parent_id: Some(CoordinatorId::new("root")?),
    })?;
    assert_json_round_trip(CoordinatorFinishReason::Completed)?;
    assert_json_round_trip(CoordinatorFinishReason::Cancelled)?;
    assert_json_round_trip(CoordinatorOutcome::Started {
        coordinator_id: CoordinatorId::new("child")?,
        parent_id: Some(CoordinatorId::new("root")?),
    })?;
    assert_json_round_trip(CoordinatorOutcome::Handled {
        handled_by: CoordinatorId::new("root")?,
        forwarded_from: Some(CoordinatorId::new("child")?),
    })?;
    assert_json_round_trip(CoordinatorOutcome::Finished {
        coordinator_id: CoordinatorId::new("child")?,
        reason: CoordinatorFinishReason::Completed,
        finished_children: vec![CoordinatorId::new("grandchild")?],
    })?;
    assert_json_round_trip(CoordinatorError::EmptyCoordinatorId)?;
    assert_json_round_trip(CoordinatorError::DuplicateCoordinatorId {
        coordinator_id: "child".to_string(),
    })?;
    assert_json_round_trip(CoordinatorError::UnknownCoordinator {
        coordinator_id: "missing".to_string(),
    })?;
    assert_json_round_trip(CoordinatorError::CannotFinishRoot {
        coordinator_id: "root".to_string(),
    })?;
    assert_json_round_trip(CoordinatorError::UnhandledRoute {
        coordinator_id: "root".to_string(),
    })?;
    assert_json_round_trip(CoordinatorError::Router {
        error: RouterError::CannotPopRoot,
    })?;
    Ok(())
}

#[test]
fn finished_coordinator_id_can_be_started_again() -> Result<(), Box<dyn std::error::Error>> {
    let mut tree = make_tree()?;
    let root = coordinator_id("root")?;
    let checkout = coordinator_id("checkout")?;
    let nested = coordinator_id("nested")?;
    let mut handler = NoOpHandler;
    tree.start_child(&root, checkout.clone(), Vec::new(), &mut handler)?;
    tree.start_child(&checkout, nested.clone(), Vec::new(), &mut handler)?;
    tree.finish(
        &checkout,
        CoordinatorFinishReason::Completed,
        Vec::new(),
        &mut handler,
    )?;
    assert!(tree.coordinator(&checkout).is_none());
    assert!(tree.coordinator(&nested).is_none());
    tree.start_child(&root, checkout.clone(), Vec::new(), &mut handler)?;
    assert!(tree.coordinator(&checkout).is_some());
    assert!(tree.coordinator(&nested).is_none());
    assert!(
        tree.children_of(&root)
            .iter()
            .any(|info| info.id == checkout)
    );
    Ok(())
}

#[test]
fn direct_start_child_runs_on_child_started() -> Result<(), Box<dyn std::error::Error>> {
    let mut tree = make_tree()?;
    let root = coordinator_id("root")?;
    let mut handler = StartChildHandler;
    let outcome = tree.start_child(
        &root,
        coordinator_id("child")?,
        vec![NavigationEvent::Push {
            route: AppRoute::Feed,
        }],
        &mut handler,
    )?;
    assert_eq!(
        outcome,
        CoordinatorOutcome::Started {
            coordinator_id: coordinator_id("child")?,
            parent_id: Some(root.clone()),
        }
    );
    assert_eq!(
        stack_routes(&tree)?,
        vec![AppRoute::Home, AppRoute::Feed, AppRoute::Settings]
    );
    Ok(())
}

#[test]
fn cascading_finish_runs_descendant_hooks_in_post_order() -> Result<(), Box<dyn std::error::Error>>
{
    let mut tree = make_tree()?;
    let root = coordinator_id("root")?;
    let a = coordinator_id("a")?;
    let b = coordinator_id("b")?;
    let c = coordinator_id("c")?;
    let d = coordinator_id("d")?;
    let mut start_handler = NoOpHandler;
    tree.start_child(&root, a.clone(), Vec::new(), &mut start_handler)?;
    tree.start_child(&a, b.clone(), Vec::new(), &mut start_handler)?;
    tree.start_child(&b, c.clone(), Vec::new(), &mut start_handler)?;
    tree.start_child(&a, d.clone(), Vec::new(), &mut start_handler)?;
    tree.apply_event(NavigationEvent::Push {
        route: AppRoute::Feed,
    })?;
    tree.apply_event(NavigationEvent::Push {
        route: AppRoute::Settings,
    })?;
    let mut handler = RecordingFinishHandler { calls: Vec::new() };
    let outcome = tree.finish(
        &a,
        CoordinatorFinishReason::Cancelled,
        Vec::new(),
        &mut handler,
    )?;
    assert_eq!(
        outcome,
        CoordinatorOutcome::Finished {
            coordinator_id: a.clone(),
            reason: CoordinatorFinishReason::Cancelled,
            finished_children: vec![c.clone(), b.clone(), d.clone()],
        }
    );
    assert_eq!(
        handler.calls,
        vec![
            (
                "b".to_string(),
                "c".to_string(),
                CoordinatorFinishReason::ParentFinished
            ),
            (
                "a".to_string(),
                "b".to_string(),
                CoordinatorFinishReason::ParentFinished
            ),
            (
                "a".to_string(),
                "d".to_string(),
                CoordinatorFinishReason::ParentFinished
            ),
            (
                "root".to_string(),
                "a".to_string(),
                CoordinatorFinishReason::Cancelled
            ),
        ]
    );
    assert_eq!(
        stack_routes(&tree)?,
        vec![
            AppRoute::Home,
            AppRoute::Feed,
            AppRoute::Settings,
            AppRoute::Feed,
            AppRoute::Settings,
            AppRoute::Feed,
            AppRoute::Settings,
        ]
    );
    assert_eq!(tree.coordinators().len(), 1);
    Ok(())
}

#[test]
fn cascade_hook_failure_rolls_back() -> Result<(), Box<dyn std::error::Error>> {
    let mut tree = make_tree()?;
    let root = coordinator_id("root")?;
    let a = coordinator_id("a")?;
    let mut handler = NoOpHandler;
    tree.start_child(&root, a.clone(), Vec::new(), &mut handler)?;
    tree.start_child(&a, coordinator_id("b")?, Vec::new(), &mut handler)?;
    tree.start_child(
        &coordinator_id("b")?,
        coordinator_id("c")?,
        Vec::new(),
        &mut handler,
    )?;
    let before = tree.clone();
    let mut failing = FailingCascadeHandler;
    let result = tree.finish(
        &a,
        CoordinatorFinishReason::Completed,
        Vec::new(),
        &mut failing,
    );
    assert_eq!(result, Err(CoordinatorError::EmptyCoordinatorId));
    assert_eq!(tree, before);
    Ok(())
}

#[test]
fn parent_finished_reason_is_reserved() -> Result<(), Box<dyn std::error::Error>> {
    let mut tree = make_tree()?;
    let root = coordinator_id("root")?;
    let child = coordinator_id("child")?;
    let mut handler = NoOpHandler;
    tree.start_child(&root, child.clone(), Vec::new(), &mut handler)?;
    let before = tree.clone();
    let result = tree.finish(
        &child,
        CoordinatorFinishReason::ParentFinished,
        Vec::new(),
        &mut handler,
    );
    assert_eq!(result, Err(CoordinatorError::ReservedFinishReason));
    assert_eq!(tree, before);
    let mut route_handler = ParentFinishedHandler;
    let result = tree.route(&child, AppRoute::Feed, &mut route_handler);
    assert_eq!(result, Err(CoordinatorError::ReservedFinishReason));
    assert_eq!(tree, before);
    Ok(())
}

#[test]
fn coordinator_tree_json_round_trip_continues() -> Result<(), Box<dyn std::error::Error>> {
    let mut tree = make_tree()?;
    let root = coordinator_id("root")?;
    let mut handler = NoOpHandler;
    tree.start_child(&root, coordinator_id("child")?, Vec::new(), &mut handler)?;
    let json = serde_json::to_string(&tree)?;
    let mut restored: CoordinatorTree<AppRoute> = serde_json::from_str(&json)?;
    assert_eq!(restored, tree);
    assert_eq!(top(&restored)?, &AppRoute::Home);
    let mut push_handler = PushHandler;
    let outcome = restored.route(&root, AppRoute::Feed, &mut push_handler)?;
    assert_eq!(
        outcome,
        CoordinatorOutcome::Handled {
            handled_by: root.clone(),
            forwarded_from: None,
        }
    );
    assert_eq!(top(&restored)?, &AppRoute::Feed);
    Ok(())
}

#[test]
fn deserialization_rejects_invalid_trees() -> Result<(), Box<dyn std::error::Error>> {
    let mut tree = make_tree()?;
    let root = coordinator_id("root")?;
    let mut handler = NoOpHandler;
    tree.start_child(&root, coordinator_id("a")?, Vec::new(), &mut handler)?;
    tree.start_child(
        &coordinator_id("a")?,
        coordinator_id("b")?,
        Vec::new(),
        &mut handler,
    )?;
    let base = serde_json::to_value(&tree)?;
    let mut cases: Vec<serde_json::Value> = Vec::new();
    let mut value = base.clone();
    value["nodes"][1]["parent_id"] = serde_json::json!(null);
    cases.push(value);
    let mut value = base.clone();
    value["nodes"][0]["parent_id"] = serde_json::json!({"value": "a"});
    value["nodes"][1]["parent_id"] = serde_json::json!({"value": "root"});
    cases.push(value);
    let mut value = base.clone();
    value["nodes"][1]["parent_id"] = serde_json::json!({"value": "missing"});
    cases.push(value);
    let mut value = base.clone();
    value["nodes"][1]["parent_id"] = serde_json::json!({"value": "b"});
    value["nodes"][2]["parent_id"] = serde_json::json!({"value": "a"});
    cases.push(value);
    let mut value = base.clone();
    let duplicate = value["nodes"][1]["id"].clone();
    value["nodes"][2]["id"] = duplicate;
    cases.push(value);
    let mut value = base.clone();
    let other = value["nodes"][1]["id"].clone();
    value["root_id"] = other;
    cases.push(value);
    for value in cases {
        assert!(serde_json::from_value::<CoordinatorTree<AppRoute>>(value).is_err());
    }
    Ok(())
}

#[test]
fn apply_event_back_pops_but_keeps_child_coordinator() -> Result<(), Box<dyn std::error::Error>> {
    let mut tree = make_tree()?;
    let root = coordinator_id("root")?;
    let child = coordinator_id("child")?;
    let mut handler = NoOpHandler;
    tree.start_child(&root, child.clone(), Vec::new(), &mut handler)?;
    tree.apply_event(NavigationEvent::Push {
        route: AppRoute::Feed,
    })?;
    tree.apply_event(NavigationEvent::Back)?;
    assert_eq!(top(&tree)?, &AppRoute::Home);
    assert!(tree.coordinator(&child).is_some());
    assert_eq!(tree.coordinators().len(), 2);
    Ok(())
}
