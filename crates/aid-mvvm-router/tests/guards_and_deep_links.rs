use aid_mvvm_router::{
    CoordinatorAction, CoordinatorError, CoordinatorHandler, CoordinatorId, CoordinatorOutcome,
    CoordinatorTree, DEFAULT_MAX_GUARD_REDIRECTS, DeepLinkError, GuardDecision, GuardError,
    NavigationEvent, NavigationGuard, NavigationGuardDecision, NavigationState, Route, RouteParam,
    RouterError, SerializedRoute, evaluate_guards, parse_deep_link, parse_deep_link_to_serialized,
};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
enum AppRoute {
    Home,
    SignIn { return_to: Option<String> },
    Profile,
    ItemDetail { id: String, query: Option<String> },
    CppGuide,
}

impl Route for AppRoute {
    fn to_serialized(&self) -> SerializedRoute {
        match self {
            Self::Home => SerializedRoute {
                path: "/home".to_owned(),
                params: Vec::new(),
            },
            Self::SignIn { return_to } => SerializedRoute {
                path: "/signin".to_owned(),
                params: return_to
                    .iter()
                    .map(|value| RouteParam {
                        key: "return_to".to_owned(),
                        value: value.clone(),
                    })
                    .collect(),
            },
            Self::Profile => SerializedRoute {
                path: "/profile".to_owned(),
                params: Vec::new(),
            },
            Self::ItemDetail { id, query } => {
                let mut params = vec![RouteParam {
                    key: "id".to_owned(),
                    value: id.clone(),
                }];
                if let Some(query) = query {
                    params.push(RouteParam {
                        key: "query".to_owned(),
                        value: query.clone(),
                    });
                }
                SerializedRoute {
                    path: "/items".to_owned(),
                    params,
                }
            }
            Self::CppGuide => SerializedRoute {
                path: "/c++".to_owned(),
                params: Vec::new(),
            },
        }
    }

    fn from_serialized(serialized: &SerializedRoute) -> Result<Self, RouterError> {
        serialized.validate()?;
        match serialized.path.as_str() {
            "/home" => Ok(Self::Home),
            "/signin" => Ok(Self::SignIn {
                return_to: serialized.param("return_to").map(str::to_owned),
            }),
            "/profile" => Ok(Self::Profile),
            "/items" => {
                let Some(id) = serialized.param("id") else {
                    return Err(RouterError::RouteDeserializationFailed {
                        message: "missing required param: id".to_owned(),
                    });
                };
                Ok(Self::ItemDetail {
                    id: id.to_owned(),
                    query: serialized.param("query").map(str::to_owned),
                })
            }
            "/c++" => Ok(Self::CppGuide),
            _ => Err(RouterError::UnknownRoute {
                path: serialized.path.clone(),
            }),
        }
    }
}

fn coordinator_id(value: &str) -> Result<CoordinatorId, Box<dyn std::error::Error>> {
    Ok(CoordinatorId::new(value)?)
}

fn initial_tree() -> Result<CoordinatorTree<AppRoute>, Box<dyn std::error::Error>> {
    Ok(CoordinatorTree::new(
        coordinator_id("root")?,
        NavigationState::with_root(AppRoute::Home),
    )?)
}

fn sign_in_route() -> AppRoute {
    AppRoute::SignIn {
        return_to: Some("/profile".to_owned()),
    }
}

fn serialized_sign_in() -> Result<SerializedRoute, Box<dyn std::error::Error>> {
    Ok(SerializedRoute::new(
        "/signin",
        vec![RouteParam::new("return_to", "/profile")?],
    )?)
}

struct AllowGuard;
impl NavigationGuard<AppRoute> for AllowGuard {
    fn evaluate(
        &self,
        _coordinator_id: &CoordinatorId,
        _route: &AppRoute,
        _state: &NavigationState<AppRoute>,
    ) -> NavigationGuardDecision<AppRoute> {
        NavigationGuardDecision::Allow
    }
}

struct DenyGuard;
impl NavigationGuard<AppRoute> for DenyGuard {
    fn evaluate(
        &self,
        _coordinator_id: &CoordinatorId,
        _route: &AppRoute,
        _state: &NavigationState<AppRoute>,
    ) -> NavigationGuardDecision<AppRoute> {
        NavigationGuardDecision::Deny {
            reason: "denied".to_owned(),
        }
    }
}

struct SignInGuard;
impl NavigationGuard<AppRoute> for SignInGuard {
    fn evaluate(
        &self,
        _coordinator_id: &CoordinatorId,
        route: &AppRoute,
        _state: &NavigationState<AppRoute>,
    ) -> NavigationGuardDecision<AppRoute> {
        if matches!(route, AppRoute::Profile) {
            NavigationGuardDecision::Redirect {
                destination: sign_in_route(),
            }
        } else {
            NavigationGuardDecision::Allow
        }
    }
}

struct DenySignInGuard;
impl NavigationGuard<AppRoute> for DenySignInGuard {
    fn evaluate(
        &self,
        _coordinator_id: &CoordinatorId,
        route: &AppRoute,
        _state: &NavigationState<AppRoute>,
    ) -> NavigationGuardDecision<AppRoute> {
        if matches!(route, AppRoute::SignIn { .. }) {
            NavigationGuardDecision::Deny {
                reason: "sign-in denied".to_owned(),
            }
        } else {
            NavigationGuardDecision::Allow
        }
    }
}

struct RedirectSignInToHomeGuard;
impl NavigationGuard<AppRoute> for RedirectSignInToHomeGuard {
    fn evaluate(
        &self,
        _coordinator_id: &CoordinatorId,
        route: &AppRoute,
        _state: &NavigationState<AppRoute>,
    ) -> NavigationGuardDecision<AppRoute> {
        if matches!(route, AppRoute::SignIn { .. }) {
            NavigationGuardDecision::Redirect {
                destination: AppRoute::Home,
            }
        } else {
            NavigationGuardDecision::Allow
        }
    }
}

struct ChainGuard;
impl NavigationGuard<AppRoute> for ChainGuard {
    fn evaluate(
        &self,
        _coordinator_id: &CoordinatorId,
        route: &AppRoute,
        _state: &NavigationState<AppRoute>,
    ) -> NavigationGuardDecision<AppRoute> {
        match route {
            AppRoute::Home => NavigationGuardDecision::Redirect {
                destination: AppRoute::Profile,
            },
            AppRoute::Profile => NavigationGuardDecision::Redirect {
                destination: sign_in_route(),
            },
            _ => NavigationGuardDecision::Allow,
        }
    }
}

struct SelfRedirectGuard;
impl NavigationGuard<AppRoute> for SelfRedirectGuard {
    fn evaluate(
        &self,
        _coordinator_id: &CoordinatorId,
        route: &AppRoute,
        _state: &NavigationState<AppRoute>,
    ) -> NavigationGuardDecision<AppRoute> {
        NavigationGuardDecision::Redirect {
            destination: route.clone(),
        }
    }
}

struct CycleGuard;
impl NavigationGuard<AppRoute> for CycleGuard {
    fn evaluate(
        &self,
        _coordinator_id: &CoordinatorId,
        route: &AppRoute,
        _state: &NavigationState<AppRoute>,
    ) -> NavigationGuardDecision<AppRoute> {
        match route {
            AppRoute::Home => NavigationGuardDecision::Redirect {
                destination: AppRoute::Profile,
            },
            AppRoute::Profile => NavigationGuardDecision::Redirect {
                destination: AppRoute::Home,
            },
            _ => NavigationGuardDecision::Allow,
        }
    }
}

struct NonRepeatingGuard;
impl NavigationGuard<AppRoute> for NonRepeatingGuard {
    fn evaluate(
        &self,
        _coordinator_id: &CoordinatorId,
        route: &AppRoute,
        _state: &NavigationState<AppRoute>,
    ) -> NavigationGuardDecision<AppRoute> {
        if let AppRoute::ItemDetail { id, .. } = route {
            NavigationGuardDecision::Redirect {
                destination: AppRoute::ItemDetail {
                    id: format!("{id}1"),
                    query: None,
                },
            }
        } else {
            NavigationGuardDecision::Allow
        }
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
        Ok(CoordinatorAction::Navigate(vec![NavigationEvent::Push {
            route: route.clone(),
        }]))
    }
}

struct ForwardChildHandler;
impl CoordinatorHandler<AppRoute> for ForwardChildHandler {
    fn handle_route(
        &mut self,
        coordinator_id: &CoordinatorId,
        route: &AppRoute,
        _state: &NavigationState<AppRoute>,
    ) -> Result<CoordinatorAction<AppRoute>, CoordinatorError> {
        if coordinator_id.as_str() == "child" {
            Ok(CoordinatorAction::ForwardToParent)
        } else {
            Ok(CoordinatorAction::Navigate(vec![NavigationEvent::Push {
                route: route.clone(),
            }]))
        }
    }
}

#[test]
fn guards_empty_and_custom_allow() -> Result<(), Box<dyn std::error::Error>> {
    let root = coordinator_id("root")?;
    let state = NavigationState::with_root(AppRoute::Home);
    let guards: Vec<&dyn NavigationGuard<AppRoute>> = Vec::new();
    assert_eq!(
        evaluate_guards(
            &root,
            AppRoute::Profile,
            &state,
            &guards,
            DEFAULT_MAX_GUARD_REDIRECTS
        )?,
        AppRoute::Profile
    );
    let guards: Vec<&dyn NavigationGuard<AppRoute>> = vec![&AllowGuard];
    assert_eq!(
        evaluate_guards(
            &root,
            AppRoute::Profile,
            &state,
            &guards,
            DEFAULT_MAX_GUARD_REDIRECTS
        )?,
        AppRoute::Profile
    );
    Ok(())
}

#[test]
fn guards_deny_returns_denied() -> Result<(), Box<dyn std::error::Error>> {
    let root = coordinator_id("root")?;
    let state = NavigationState::with_root(AppRoute::Home);
    let guards: Vec<&dyn NavigationGuard<AppRoute>> = vec![&DenyGuard];
    assert_eq!(
        evaluate_guards(
            &root,
            AppRoute::Profile,
            &state,
            &guards,
            DEFAULT_MAX_GUARD_REDIRECTS
        ),
        Err(GuardError::Denied {
            reason: "denied".to_owned()
        })
    );
    Ok(())
}

#[test]
fn guards_sign_in_redirect() -> Result<(), Box<dyn std::error::Error>> {
    let root = coordinator_id("root")?;
    let state = NavigationState::with_root(AppRoute::Home);
    let guards: Vec<&dyn NavigationGuard<AppRoute>> = vec![&SignInGuard];
    assert_eq!(
        evaluate_guards(
            &root,
            AppRoute::Profile,
            &state,
            &guards,
            DEFAULT_MAX_GUARD_REDIRECTS
        )?,
        sign_in_route()
    );
    Ok(())
}

#[test]
fn guards_redirected_route_is_reevaluated() -> Result<(), Box<dyn std::error::Error>> {
    let root = coordinator_id("root")?;
    let state = NavigationState::with_root(AppRoute::Home);
    let guards: Vec<&dyn NavigationGuard<AppRoute>> =
        vec![&SignInGuard, &RedirectSignInToHomeGuard];
    assert_eq!(
        evaluate_guards(
            &root,
            AppRoute::Profile,
            &state,
            &guards,
            DEFAULT_MAX_GUARD_REDIRECTS
        )?,
        AppRoute::Home
    );
    let guards: Vec<&dyn NavigationGuard<AppRoute>> = vec![&SignInGuard, &DenySignInGuard];
    assert_eq!(
        evaluate_guards(
            &root,
            AppRoute::Profile,
            &state,
            &guards,
            DEFAULT_MAX_GUARD_REDIRECTS
        ),
        Err(GuardError::Denied {
            reason: "sign-in denied".to_owned()
        })
    );
    Ok(())
}

#[test]
fn guards_multi_step_chain_within_limit() -> Result<(), Box<dyn std::error::Error>> {
    let root = coordinator_id("root")?;
    let state = NavigationState::with_root(AppRoute::Home);
    let guards: Vec<&dyn NavigationGuard<AppRoute>> = vec![&ChainGuard];
    assert_eq!(
        evaluate_guards(&root, AppRoute::Home, &state, &guards, 2)?,
        sign_in_route()
    );
    Ok(())
}

#[test]
fn guards_self_redirect_and_cycle_are_loops() -> Result<(), Box<dyn std::error::Error>> {
    let root = coordinator_id("root")?;
    let state = NavigationState::with_root(AppRoute::Home);
    let guards: Vec<&dyn NavigationGuard<AppRoute>> = vec![&SelfRedirectGuard];
    assert_eq!(
        evaluate_guards(
            &root,
            AppRoute::Home,
            &state,
            &guards,
            DEFAULT_MAX_GUARD_REDIRECTS
        ),
        Err(GuardError::RedirectLoop {
            max_redirects: DEFAULT_MAX_GUARD_REDIRECTS
        })
    );
    let guards: Vec<&dyn NavigationGuard<AppRoute>> = vec![&CycleGuard];
    assert_eq!(
        evaluate_guards(
            &root,
            AppRoute::Home,
            &state,
            &guards,
            DEFAULT_MAX_GUARD_REDIRECTS
        ),
        Err(GuardError::RedirectLoop {
            max_redirects: DEFAULT_MAX_GUARD_REDIRECTS
        })
    );
    Ok(())
}

#[test]
fn guards_non_repeating_chain_exceeding_limit() -> Result<(), Box<dyn std::error::Error>> {
    let root = coordinator_id("root")?;
    let state = NavigationState::with_root(AppRoute::Home);
    let guards: Vec<&dyn NavigationGuard<AppRoute>> = vec![&NonRepeatingGuard];
    let route = AppRoute::ItemDetail {
        id: "1".to_owned(),
        query: None,
    };
    assert_eq!(
        evaluate_guards(&root, route, &state, &guards, 2),
        Err(GuardError::RedirectLoop { max_redirects: 2 })
    );
    Ok(())
}

#[test]
fn guard_decision_conversions() -> Result<(), Box<dyn std::error::Error>> {
    assert_eq!(
        GuardDecision::Allow.to_typed::<AppRoute>()?,
        NavigationGuardDecision::Allow
    );
    assert_eq!(
        GuardDecision::Deny {
            reason: "no".to_owned()
        }
        .to_typed::<AppRoute>()?,
        NavigationGuardDecision::Deny {
            reason: "no".to_owned()
        }
    );
    let typed = GuardDecision::Redirect {
        destination: serialized_sign_in()?,
    }
    .to_typed::<AppRoute>()?;
    assert_eq!(
        typed,
        NavigationGuardDecision::Redirect {
            destination: sign_in_route()
        }
    );
    assert_eq!(
        typed.to_serialized(),
        GuardDecision::Redirect {
            destination: serialized_sign_in()?
        }
    );
    Ok(())
}

fn json_round_trip<T>(value: T) -> Result<T, Box<dyn std::error::Error>>
where
    T: serde::Serialize + serde::de::DeserializeOwned + PartialEq + std::fmt::Debug,
{
    let json = serde_json::to_string(&value)?;
    Ok(serde_json::from_str(&json)?)
}

#[test]
fn guard_and_error_json_round_trips() -> Result<(), Box<dyn std::error::Error>> {
    assert_eq!(json_round_trip(GuardDecision::Allow)?, GuardDecision::Allow);
    assert_eq!(
        json_round_trip(GuardDecision::Deny {
            reason: "no".to_owned()
        })?,
        GuardDecision::Deny {
            reason: "no".to_owned()
        }
    );
    assert_eq!(
        json_round_trip(GuardDecision::Redirect {
            destination: serialized_sign_in()?
        })?,
        GuardDecision::Redirect {
            destination: serialized_sign_in()?
        }
    );
    assert_eq!(
        json_round_trip(GuardError::Denied {
            reason: "no".to_owned()
        })?,
        GuardError::Denied {
            reason: "no".to_owned()
        }
    );
    assert_eq!(
        json_round_trip(GuardError::RedirectLoop { max_redirects: 8 })?,
        GuardError::RedirectLoop { max_redirects: 8 }
    );
    assert_eq!(
        json_round_trip(DeepLinkError::Unknown {
            path: "/x".to_owned()
        })?,
        DeepLinkError::Unknown {
            path: "/x".to_owned()
        }
    );
    assert_eq!(
        json_round_trip(DeepLinkError::Malformed {
            link: "/x".to_owned(),
            message: "bad".to_owned()
        })?,
        DeepLinkError::Malformed {
            link: "/x".to_owned(),
            message: "bad".to_owned()
        }
    );
    assert_eq!(
        json_round_trip(CoordinatorError::Guard {
            error: GuardError::Denied {
                reason: "no".to_owned()
            }
        })?,
        CoordinatorError::Guard {
            error: GuardError::Denied {
                reason: "no".to_owned()
            }
        }
    );
    assert_eq!(
        json_round_trip(CoordinatorError::DeepLink {
            error: DeepLinkError::Unknown {
                path: "/x".to_owned()
            }
        })?,
        CoordinatorError::DeepLink {
            error: DeepLinkError::Unknown {
                path: "/x".to_owned()
            }
        }
    );
    Ok(())
}

#[test]
fn deep_link_path_only() -> Result<(), Box<dyn std::error::Error>> {
    assert_eq!(
        parse_deep_link::<AppRoute>("/items?id=42&query=hello+world")?,
        AppRoute::ItemDetail {
            id: "42".to_owned(),
            query: Some("hello world".to_owned())
        }
    );
    Ok(())
}

#[test]
fn deep_link_http_and_https() -> Result<(), Box<dyn std::error::Error>> {
    assert_eq!(
        parse_deep_link::<AppRoute>("https://example.com/items?id=42#top")?,
        AppRoute::ItemDetail {
            id: "42".to_owned(),
            query: None
        }
    );
    let serialized = parse_deep_link_to_serialized("https://example.com")?;
    assert_eq!(serialized.path, "/");
    assert!(serialized.params.is_empty());
    assert_eq!(
        parse_deep_link_to_serialized("http://example.com/items?id=42")?.path,
        "/items"
    );
    Ok(())
}

#[test]
fn deep_link_custom_scheme() -> Result<(), Box<dyn std::error::Error>> {
    let expected = AppRoute::ItemDetail {
        id: "42".to_owned(),
        query: None,
    };
    assert_eq!(
        parse_deep_link::<AppRoute>("myapp://items?id=42")?,
        expected
    );
    assert_eq!(
        parse_deep_link::<AppRoute>("myapp:///items?id=42")?,
        expected
    );
    Ok(())
}

#[test]
fn deep_link_percent_decoding() -> Result<(), Box<dyn std::error::Error>> {
    assert_eq!(
        parse_deep_link::<AppRoute>("/items?id=42&query=hello%20world")?,
        AppRoute::ItemDetail {
            id: "42".to_owned(),
            query: Some("hello world".to_owned())
        }
    );
    assert_eq!(
        parse_deep_link::<AppRoute>("/items?id=42&query=%C3%A9")?,
        AppRoute::ItemDetail {
            id: "42".to_owned(),
            query: Some("é".to_owned())
        }
    );
    assert_eq!(
        parse_deep_link::<AppRoute>("/items?id=42&query=a%2Bb")?,
        AppRoute::ItemDetail {
            id: "42".to_owned(),
            query: Some("a+b".to_owned())
        }
    );
    assert_eq!(parse_deep_link::<AppRoute>("/c++")?, AppRoute::CppGuide);
    assert_eq!(parse_deep_link::<AppRoute>("/c%2B%2B")?, AppRoute::CppGuide);
    Ok(())
}

#[test]
fn deep_link_flag_empty_query_and_fragment() -> Result<(), Box<dyn std::error::Error>> {
    assert_eq!(
        parse_deep_link::<AppRoute>("/items?id=42&query")?,
        AppRoute::ItemDetail {
            id: "42".to_owned(),
            query: Some(String::new())
        }
    );
    assert_eq!(parse_deep_link::<AppRoute>("/home?")?, AppRoute::Home);
    assert_eq!(
        parse_deep_link::<AppRoute>("/home#section")?,
        AppRoute::Home
    );
    Ok(())
}

#[test]
fn deep_link_unknown_vs_malformed() -> Result<(), Box<dyn std::error::Error>> {
    assert!(matches!(
        parse_deep_link::<AppRoute>("/unknown"),
        Err(DeepLinkError::Unknown { .. })
    ));
    assert!(matches!(
        parse_deep_link::<AppRoute>("/nope?id=1"),
        Err(DeepLinkError::Unknown { .. })
    ));
    let malformed = [
        "",
        " /home",
        "/ho me",
        "home",
        "1app://items?id=42",
        "https:///items",
        "myapp://",
        "/items?id=%2",
        "/items?id=%ZZ",
        "/items?id=%FF",
        "/home?&&",
        "/home?=value",
        "/items",
        "//example.com/home",
        "/%2Fexample.com/home",
        "/home%00",
        "/home%0A",
        "/home%7F",
        "/home%C2%85",
    ];
    for link in malformed {
        assert!(
            matches!(
                parse_deep_link::<AppRoute>(link),
                Err(DeepLinkError::Malformed { .. })
            ),
            "expected Malformed for {link:?}"
        );
    }
    Ok(())
}

#[test]
fn coordinator_route_guarded_allow_and_redirect() -> Result<(), Box<dyn std::error::Error>> {
    let mut tree = initial_tree()?;
    let mut handler = PushHandler;
    let guards: Vec<&dyn NavigationGuard<AppRoute>> = Vec::new();
    let outcome = tree.route_guarded(
        &coordinator_id("root")?,
        AppRoute::Profile,
        &mut handler,
        &guards,
    )?;
    assert_eq!(
        outcome,
        CoordinatorOutcome::Handled {
            handled_by: coordinator_id("root")?,
            forwarded_from: None
        }
    );
    assert_eq!(tree.navigation().active_stack_top()?, &AppRoute::Profile);

    let mut tree = initial_tree()?;
    let guards: Vec<&dyn NavigationGuard<AppRoute>> = vec![&SignInGuard];
    tree.route_guarded(
        &coordinator_id("root")?,
        AppRoute::Profile,
        &mut handler,
        &guards,
    )?;
    assert_eq!(tree.navigation().active_stack_top()?, &sign_in_route());
    Ok(())
}

#[test]
fn coordinator_route_guarded_deny_and_loop_roll_back() -> Result<(), Box<dyn std::error::Error>> {
    let mut tree = initial_tree()?;
    let mut handler = PushHandler;
    let before = tree.navigation().clone();
    let guards: Vec<&dyn NavigationGuard<AppRoute>> = vec![&DenyGuard];
    assert!(matches!(
        tree.route_guarded(
            &coordinator_id("root")?,
            AppRoute::Profile,
            &mut handler,
            &guards
        ),
        Err(CoordinatorError::Guard {
            error: GuardError::Denied { .. }
        })
    ));
    assert_eq!(tree.navigation(), &before);

    let guards: Vec<&dyn NavigationGuard<AppRoute>> = vec![&SelfRedirectGuard];
    assert!(matches!(
        tree.route_guarded(
            &coordinator_id("root")?,
            AppRoute::Profile,
            &mut handler,
            &guards
        ),
        Err(CoordinatorError::Guard {
            error: GuardError::RedirectLoop { .. }
        })
    ));
    assert_eq!(tree.navigation(), &before);
    Ok(())
}

#[test]
fn coordinator_route_guarded_unknown_coordinator() -> Result<(), Box<dyn std::error::Error>> {
    let mut tree = initial_tree()?;
    let mut handler = PushHandler;
    let before = tree.navigation().clone();
    let guards: Vec<&dyn NavigationGuard<AppRoute>> = Vec::new();
    assert!(matches!(
        tree.route_guarded(
            &coordinator_id("missing")?,
            AppRoute::Profile,
            &mut handler,
            &guards
        ),
        Err(CoordinatorError::UnknownCoordinator { .. })
    ));
    assert_eq!(tree.navigation(), &before);
    Ok(())
}

#[test]
fn coordinator_route_guarded_forwards_child_to_parent() -> Result<(), Box<dyn std::error::Error>> {
    let mut tree = initial_tree()?;
    let mut handler = ForwardChildHandler;
    tree.start_child(
        &coordinator_id("root")?,
        coordinator_id("child")?,
        Vec::new(),
        &mut handler,
    )?;
    let guards: Vec<&dyn NavigationGuard<AppRoute>> = Vec::new();
    let outcome = tree.route_guarded(
        &coordinator_id("child")?,
        AppRoute::Profile,
        &mut handler,
        &guards,
    )?;
    assert_eq!(
        outcome,
        CoordinatorOutcome::Handled {
            handled_by: coordinator_id("root")?,
            forwarded_from: Some(coordinator_id("child")?)
        }
    );
    assert_eq!(tree.navigation().active_stack_top()?, &AppRoute::Profile);
    Ok(())
}

#[test]
fn coordinator_route_deep_link_allow_and_redirect() -> Result<(), Box<dyn std::error::Error>> {
    let mut tree = initial_tree()?;
    let mut handler = PushHandler;
    let guards: Vec<&dyn NavigationGuard<AppRoute>> = Vec::new();
    tree.route_deep_link(
        &coordinator_id("root")?,
        "/items?id=42",
        &mut handler,
        &guards,
    )?;
    assert_eq!(
        tree.navigation().active_stack_top()?,
        &AppRoute::ItemDetail {
            id: "42".to_owned(),
            query: None
        }
    );

    let mut tree = initial_tree()?;
    let guards: Vec<&dyn NavigationGuard<AppRoute>> = vec![&SignInGuard];
    tree.route_deep_link(&coordinator_id("root")?, "/profile", &mut handler, &guards)?;
    assert_eq!(tree.navigation().active_stack_top()?, &sign_in_route());
    Ok(())
}

#[test]
fn coordinator_route_deep_link_deny_rolls_back() -> Result<(), Box<dyn std::error::Error>> {
    let mut tree = initial_tree()?;
    let mut handler = PushHandler;
    let before = tree.navigation().clone();
    let guards: Vec<&dyn NavigationGuard<AppRoute>> = vec![&DenyGuard];
    assert!(matches!(
        tree.route_deep_link(
            &coordinator_id("root")?,
            "/items?id=42",
            &mut handler,
            &guards
        ),
        Err(CoordinatorError::Guard {
            error: GuardError::Denied { .. }
        })
    ));
    assert_eq!(tree.navigation(), &before);
    Ok(())
}

#[test]
fn coordinator_route_deep_link_unknown_and_malformed_roll_back()
-> Result<(), Box<dyn std::error::Error>> {
    let mut tree = initial_tree()?;
    let mut handler = PushHandler;
    let before = tree.navigation().clone();
    let guards: Vec<&dyn NavigationGuard<AppRoute>> = Vec::new();
    assert!(matches!(
        tree.route_deep_link(&coordinator_id("root")?, "/unknown", &mut handler, &guards),
        Err(CoordinatorError::DeepLink {
            error: DeepLinkError::Unknown { .. }
        })
    ));
    assert_eq!(tree.navigation(), &before);
    assert!(matches!(
        tree.route_deep_link(&coordinator_id("root")?, "/items", &mut handler, &guards),
        Err(CoordinatorError::DeepLink {
            error: DeepLinkError::Malformed { .. }
        })
    ));
    assert_eq!(tree.navigation(), &before);
    Ok(())
}

#[test]
fn coordinator_route_unchanged() -> Result<(), Box<dyn std::error::Error>> {
    let mut tree = initial_tree()?;
    let mut handler = PushHandler;
    tree.route(&coordinator_id("root")?, AppRoute::Profile, &mut handler)?;
    assert_eq!(tree.navigation().active_stack_top()?, &AppRoute::Profile);
    Ok(())
}
