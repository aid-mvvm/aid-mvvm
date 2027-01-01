use aid_mvvm_core::EffectId;
use aid_mvvm_router::{
    CoordinatorAction, CoordinatorFinishReason, CoordinatorHandler, CoordinatorId, CoordinatorTree,
    DeepLinkTabPolicy, DocumentTab, ModalPresentation, NavigationCommand, NavigationEvent,
    NavigationGuard, NavigationGuardDecision, NavigationState, NavigationTransition,
    NavigationTransitionDefaults, NavigationTransitionKind, NavigationTransitionKind as Kind,
    ResolvedNavigationTransition, Route, RouterError, SerializedNavigationCommand,
    SerializedNavigationEvent, SerializedNavigationState, SerializedRoute, SerializedTabWorkspace,
    SerializedTabWorkspaceCommand, SerializedTabWorkspaceEvent, SlideDirection, TabId,
    TabPlacement, TabWorkspace, TabWorkspaceCommand, TabWorkspaceEvent, TransitionDirection,
    TransitionEasing, TransitionTiming, built_in_default_transition, reduce_navigation_command,
    reduce_navigation_deep_link, reduce_serialized_navigation_command,
    reduce_serialized_tab_workspace_command, reduce_tab_workspace_command,
    resolve_navigation_transition, resolve_reduced_motion, resolve_transition_for_reduced_motion,
};
use serde::{Deserialize, Serialize};

type TestResult = Result<(), Box<dyn std::error::Error>>;
type StateResult = Result<NavigationState<TestRoute>, Box<dyn std::error::Error>>;
type WorkspaceResult = Result<TabWorkspace<TestRoute>, Box<dyn std::error::Error>>;
type TreeResult = Result<CoordinatorTree<TestRoute>, Box<dyn std::error::Error>>;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
enum TestRoute {
    Home,
    Details,
    Settings,
    Modal,
    Other,
}

impl Route for TestRoute {
    fn default_transition(&self, kind: NavigationTransitionKind) -> Option<NavigationTransition> {
        match self {
            TestRoute::Details => match kind {
                NavigationTransitionKind::Push => Some(NavigationTransition::Slide {
                    direction: SlideDirection::Leading,
                    timing: TransitionTiming::PlatformDefault,
                }),
                NavigationTransitionKind::PresentModal => Some(NavigationTransition::Slide {
                    direction: SlideDirection::Up,
                    timing: TransitionTiming::PlatformDefault,
                }),
                _ => None,
            },
            _ => None,
        }
    }

    fn to_serialized(&self) -> SerializedRoute {
        let path = match self {
            TestRoute::Home => "/home",
            TestRoute::Details => "/details",
            TestRoute::Settings => "/settings",
            TestRoute::Modal => "/modal",
            TestRoute::Other => "/other",
        };
        match SerializedRoute::from_path(path) {
            Ok(route) => route,
            Err(_) => SerializedRoute {
                path: path.to_owned(),
                params: Vec::new(),
            },
        }
    }

    fn from_serialized(serialized: &SerializedRoute) -> Result<Self, RouterError> {
        match serialized.path.as_str() {
            "/home" => Ok(TestRoute::Home),
            "/details" => Ok(TestRoute::Details),
            "/settings" => Ok(TestRoute::Settings),
            "/modal" => Ok(TestRoute::Modal),
            "/other" => Ok(TestRoute::Other),
            _ => Err(RouterError::UnknownRoute {
                path: serialized.path.clone(),
            }),
        }
    }
}

fn home_state() -> StateResult {
    Ok(NavigationState::with_root(TestRoute::Home))
}

fn require_transition(transition: &Option<ResolvedNavigationTransition>) -> TestResult {
    match transition {
        Some(_) => Ok(()),
        None => Err("expected a resolved transition, got None".into()),
    }
}

fn assert_transition(
    transition: &Option<ResolvedNavigationTransition>,
    kind: NavigationTransitionKind,
    expected: &NavigationTransition,
    direction: TransitionDirection,
) -> TestResult {
    require_transition(transition)?;
    match transition {
        Some(resolved) => {
            assert_eq!(resolved.kind, kind);
            assert_eq!(&resolved.transition, expected);
            assert_eq!(resolved.direction, direction);
            Ok(())
        }
        None => Err("expected a resolved transition, got None".into()),
    }
}

fn assert_no_transition(transition: &Option<ResolvedNavigationTransition>) -> TestResult {
    match transition {
        None => Ok(()),
        Some(resolved) => Err(format!("expected no transition, got {resolved:?}").into()),
    }
}

fn push_command(route: TestRoute) -> NavigationCommand<TestRoute> {
    NavigationCommand::new(NavigationEvent::Push { route })
}

fn defaults() -> NavigationTransitionDefaults {
    NavigationTransitionDefaults::default()
}

fn slide(direction: SlideDirection) -> NavigationTransition {
    NavigationTransition::Slide {
        direction,
        timing: TransitionTiming::PlatformDefault,
    }
}

fn fade() -> NavigationTransition {
    NavigationTransition::Fade {
        timing: TransitionTiming::PlatformDefault,
    }
}

fn duration(ms: u32, easing: TransitionEasing) -> TransitionTiming {
    TransitionTiming::Duration {
        duration_ms: ms,
        easing,
    }
}

fn workspace() -> WorkspaceResult {
    Ok(TabWorkspace::with_pinned_home(
        TabId::new("home")?,
        "Home".to_owned(),
        TestRoute::Home,
    ))
}

fn workspace_with_second() -> WorkspaceResult {
    let ws = workspace()?;
    let reduction = reduce_tab_workspace_command(
        &ws,
        TabWorkspaceCommand::new(TabWorkspaceEvent::Open {
            tab_id: TabId::new("second")?,
            title: "Second".to_owned(),
            root: TestRoute::Details,
            placement: TabPlacement::End,
        }),
        &defaults(),
        &mut 1u64,
    )?;
    Ok(reduction.state)
}

// 1. Built-in defaults

#[test]
fn push_uses_platform_default_forward() -> TestResult {
    let state = home_state()?;
    let mut seq = 1u64;
    let reduction = reduce_navigation_command(
        &state,
        push_command(TestRoute::Other),
        &defaults(),
        &mut seq,
    )?;
    assert_transition(
        &reduction.transition,
        Kind::Push,
        &NavigationTransition::PlatformDefault,
        TransitionDirection::Forward,
    )?;
    assert_eq!(seq, 2);
    Ok(())
}

#[test]
fn push_without_route_default_uses_platform_default() -> TestResult {
    let state = home_state()?;
    let mut seq = 1u64;
    let reduction = reduce_navigation_command(
        &state,
        push_command(TestRoute::Other),
        &defaults(),
        &mut seq,
    )?;
    assert_transition(
        &reduction.transition,
        Kind::Push,
        &NavigationTransition::PlatformDefault,
        TransitionDirection::Forward,
    )?;
    Ok(())
}

#[test]
fn pop_reverses_entering_slide_transition() -> TestResult {
    let state = home_state()?;
    let mut seq = 1u64;
    let pushed = reduce_navigation_command(
        &state,
        push_command(TestRoute::Details),
        &defaults(),
        &mut seq,
    )?;
    let popped = reduce_navigation_command(
        &pushed.state,
        NavigationCommand::new(NavigationEvent::Pop),
        &defaults(),
        &mut seq,
    )?;
    assert_transition(
        &popped.transition,
        Kind::Pop,
        &slide(SlideDirection::Trailing),
        TransitionDirection::Reverse,
    )?;
    Ok(())
}

#[test]
fn pop_without_route_default_uses_platform_default_reverse() -> TestResult {
    let state = home_state()?;
    let mut seq = 1u64;
    let pushed = reduce_navigation_command(
        &state,
        push_command(TestRoute::Other),
        &defaults(),
        &mut seq,
    )?;
    let popped = reduce_navigation_command(
        &pushed.state,
        NavigationCommand::new(NavigationEvent::Pop),
        &defaults(),
        &mut seq,
    )?;
    assert_transition(
        &popped.transition,
        Kind::Pop,
        &NavigationTransition::PlatformDefault,
        TransitionDirection::Reverse,
    )?;
    Ok(())
}

#[test]
fn pop_to_root_uses_reverse_direction() -> TestResult {
    let state = home_state()?;
    let mut seq = 1u64;
    let pushed = reduce_navigation_command(
        &state,
        push_command(TestRoute::Other),
        &defaults(),
        &mut seq,
    )?;
    let pushed = reduce_navigation_command(
        &pushed.state,
        push_command(TestRoute::Settings),
        &defaults(),
        &mut seq,
    )?;
    let reduction = reduce_navigation_command(
        &pushed.state,
        NavigationCommand::new(NavigationEvent::PopToRoot),
        &defaults(),
        &mut seq,
    )?;
    match &reduction.transition {
        Some(resolved) => {
            assert_eq!(resolved.kind, Kind::PopToRoot);
            assert_eq!(resolved.direction, TransitionDirection::Reverse);
            Ok(())
        }
        None => Err("expected transition".into()),
    }
}

#[test]
fn pop_to_depth_uses_reverse_direction() -> TestResult {
    let state = home_state()?;
    let mut seq = 1u64;
    let pushed = reduce_navigation_command(
        &state,
        push_command(TestRoute::Other),
        &defaults(),
        &mut seq,
    )?;
    let pushed = reduce_navigation_command(
        &pushed.state,
        push_command(TestRoute::Settings),
        &defaults(),
        &mut seq,
    )?;
    let reduction = reduce_navigation_command(
        &pushed.state,
        NavigationCommand::new(NavigationEvent::PopToDepth { depth: 1 }),
        &defaults(),
        &mut seq,
    )?;
    match &reduction.transition {
        Some(resolved) => {
            assert_eq!(resolved.kind, Kind::PopToDepth);
            assert_eq!(resolved.direction, TransitionDirection::Reverse);
            Ok(())
        }
        None => Err("expected transition".into()),
    }
}

#[test]
fn present_modal_uses_platform_default_forward_and_carries_presentation() -> TestResult {
    let state = home_state()?;
    let mut seq = 1u64;
    let presentation = ModalPresentation::FullScreen;
    let reduction = reduce_navigation_command(
        &state,
        NavigationCommand::new(NavigationEvent::PresentModal {
            route: TestRoute::Modal,
            presentation: presentation.clone(),
        }),
        &defaults(),
        &mut seq,
    )?;
    assert_transition(
        &reduction.transition,
        Kind::PresentModal,
        &NavigationTransition::PlatformDefault,
        TransitionDirection::Forward,
    )?;
    match &reduction.transition {
        Some(resolved) => {
            assert_eq!(resolved.modal_presentation.as_ref(), Some(&presentation));
            Ok(())
        }
        None => Err("expected transition".into()),
    }
}

#[test]
fn dismiss_modal_uses_reverse_and_carries_presentation() -> TestResult {
    let state = home_state()?;
    let mut seq = 1u64;
    let presented = reduce_navigation_command(
        &state,
        NavigationCommand::new(NavigationEvent::PresentModal {
            route: TestRoute::Modal,
            presentation: ModalPresentation::Sheet,
        }),
        &defaults(),
        &mut seq,
    )?;
    let reduction = reduce_navigation_command(
        &presented.state,
        NavigationCommand::new(NavigationEvent::DismissModal),
        &defaults(),
        &mut seq,
    )?;
    assert_transition(
        &reduction.transition,
        Kind::DismissModal,
        &NavigationTransition::PlatformDefault,
        TransitionDirection::Reverse,
    )?;
    match &reduction.transition {
        Some(resolved) => {
            assert_eq!(
                resolved.modal_presentation.as_ref(),
                Some(&ModalPresentation::Sheet)
            );
            Ok(())
        }
        None => Err("expected transition".into()),
    }
}

#[test]
fn dismiss_all_modals_uses_reverse_and_carries_presentation() -> TestResult {
    let state = home_state()?;
    let mut seq = 1u64;
    let presented = reduce_navigation_command(
        &state,
        NavigationCommand::new(NavigationEvent::PresentModal {
            route: TestRoute::Modal,
            presentation: ModalPresentation::Alert,
        }),
        &defaults(),
        &mut seq,
    )?;
    let reduction = reduce_navigation_command(
        &presented.state,
        NavigationCommand::new(NavigationEvent::DismissAllModals),
        &defaults(),
        &mut seq,
    )?;
    match &reduction.transition {
        Some(resolved) => {
            assert_eq!(resolved.kind, Kind::DismissAllModals);
            assert_eq!(resolved.direction, TransitionDirection::Reverse);
            assert_eq!(
                resolved.modal_presentation.as_ref(),
                Some(&ModalPresentation::Alert)
            );
            Ok(())
        }
        None => Err("expected transition".into()),
    }
}

#[test]
fn back_dismissing_modal_uses_reverse_and_carries_presentation() -> TestResult {
    let state = home_state()?;
    let mut seq = 1u64;
    let presented = reduce_navigation_command(
        &state,
        NavigationCommand::new(NavigationEvent::PresentModal {
            route: TestRoute::Modal,
            presentation: ModalPresentation::FullScreen,
        }),
        &defaults(),
        &mut seq,
    )?;
    let reduction = reduce_navigation_command(
        &presented.state,
        NavigationCommand::new(NavigationEvent::Back),
        &defaults(),
        &mut seq,
    )?;
    match &reduction.transition {
        Some(resolved) => {
            assert_eq!(resolved.kind, Kind::DismissModal);
            assert_eq!(resolved.direction, TransitionDirection::Reverse);
            assert_eq!(
                resolved.modal_presentation.as_ref(),
                Some(&ModalPresentation::FullScreen)
            );
            Ok(())
        }
        None => Err("expected transition".into()),
    }
}

#[test]
fn back_popping_inside_modal_uses_pop_reverse() -> TestResult {
    let state = home_state()?;
    let mut seq = 1u64;
    let presented = reduce_navigation_command(
        &state,
        NavigationCommand::new(NavigationEvent::PresentModal {
            route: TestRoute::Modal,
            presentation: ModalPresentation::Sheet,
        }),
        &defaults(),
        &mut seq,
    )?;
    let pushed = reduce_navigation_command(
        &presented.state,
        push_command(TestRoute::Other),
        &defaults(),
        &mut seq,
    )?;
    let reduction = reduce_navigation_command(
        &pushed.state,
        NavigationCommand::new(NavigationEvent::Back),
        &defaults(),
        &mut seq,
    )?;
    match &reduction.transition {
        Some(resolved) => {
            assert_eq!(resolved.kind, Kind::Pop);
            assert_eq!(resolved.direction, TransitionDirection::Reverse);
            Ok(())
        }
        None => Err("expected transition".into()),
    }
}

#[test]
fn switch_tab_defaults_to_none_neutral() -> TestResult {
    let state = NavigationState::with_tabs(
        vec![
            (TabId::new("a")?, TestRoute::Home),
            (TabId::new("b")?, TestRoute::Details),
        ],
        TabId::new("a")?,
    )?;
    let mut seq = 1u64;
    let reduction = reduce_navigation_command(
        &state,
        NavigationCommand::new(NavigationEvent::SwitchTab {
            tab_id: TabId::new("b")?,
        }),
        &defaults(),
        &mut seq,
    )?;
    assert_transition(
        &reduction.transition,
        Kind::SwitchTab,
        &NavigationTransition::None,
        TransitionDirection::Neutral,
    )?;
    Ok(())
}

#[test]
fn switch_tab_uses_app_wide_default_fade() -> TestResult {
    let state = NavigationState::with_tabs(
        vec![
            (TabId::new("a")?, TestRoute::Home),
            (TabId::new("b")?, TestRoute::Details),
        ],
        TabId::new("a")?,
    )?;
    let mut d = defaults();
    d.switch_tab = Some(fade());
    let mut seq = 1u64;
    let reduction = reduce_navigation_command(
        &state,
        NavigationCommand::new(NavigationEvent::SwitchTab {
            tab_id: TabId::new("b")?,
        }),
        &d,
        &mut seq,
    )?;
    assert_transition(
        &reduction.transition,
        Kind::SwitchTab,
        &fade(),
        TransitionDirection::Neutral,
    )?;
    Ok(())
}

#[test]
fn switch_tab_uses_per_command_override() -> TestResult {
    let state = NavigationState::with_tabs(
        vec![
            (TabId::new("a")?, TestRoute::Home),
            (TabId::new("b")?, TestRoute::Details),
        ],
        TabId::new("a")?,
    )?;
    let mut seq = 1u64;
    let reduction = reduce_navigation_command(
        &state,
        NavigationCommand::with_transition(
            NavigationEvent::SwitchTab {
                tab_id: TabId::new("b")?,
            },
            NavigationTransition::Scale {
                timing: TransitionTiming::PlatformDefault,
            },
        ),
        &defaults(),
        &mut seq,
    )?;
    assert_transition(
        &reduction.transition,
        Kind::SwitchTab,
        &NavigationTransition::Scale {
            timing: TransitionTiming::PlatformDefault,
        },
        TransitionDirection::Neutral,
    )?;
    Ok(())
}

#[test]
fn replace_uses_fade_neutral() -> TestResult {
    let state = home_state()?;
    let mut seq = 1u64;
    let reduction = reduce_navigation_command(
        &state,
        NavigationCommand::new(NavigationEvent::Replace {
            route: TestRoute::Other,
        }),
        &defaults(),
        &mut seq,
    )?;
    assert_transition(
        &reduction.transition,
        Kind::Replace,
        &fade(),
        TransitionDirection::Neutral,
    )?;
    Ok(())
}

#[test]
fn reset_uses_fade_neutral() -> TestResult {
    let state = home_state()?;
    let mut seq = 1u64;
    let reduction = reduce_navigation_command(
        &state,
        NavigationCommand::new(NavigationEvent::Reset {
            root: TestRoute::Other,
        }),
        &defaults(),
        &mut seq,
    )?;
    assert_transition(
        &reduction.transition,
        Kind::Reset,
        &fade(),
        TransitionDirection::Neutral,
    )?;
    Ok(())
}

#[test]
fn deep_link_uses_none_neutral_and_ignores_defaults() -> TestResult {
    let state = home_state()?;
    let mut d = defaults();
    d.push = Some(fade());
    let mut seq = 1u64;
    let reduction =
        reduce_navigation_deep_link(&state, push_command(TestRoute::Details).event, &d, &mut seq)?;
    assert_transition(
        &reduction.transition,
        Kind::DeepLink,
        &NavigationTransition::None,
        TransitionDirection::Neutral,
    )?;
    Ok(())
}

#[test]
fn built_in_defaults_cover_all_kinds() -> TestResult {
    assert_eq!(
        built_in_default_transition(Kind::Push).0,
        NavigationTransition::PlatformDefault
    );
    assert_eq!(
        built_in_default_transition(Kind::Pop).0,
        NavigationTransition::PlatformDefault
    );
    assert_eq!(
        built_in_default_transition(Kind::SwitchTab).0,
        NavigationTransition::None
    );
    assert_eq!(built_in_default_transition(Kind::Replace).0, fade());
    assert_eq!(
        built_in_default_transition(Kind::DeepLink).0,
        NavigationTransition::None
    );
    assert_eq!(
        built_in_default_transition(Kind::Restore).0,
        NavigationTransition::None
    );
    Ok(())
}

// 2. Precedence

#[test]
fn per_command_override_beats_route_default() -> TestResult {
    let state = home_state()?;
    let mut seq = 1u64;
    let reduction = reduce_navigation_command(
        &state,
        NavigationCommand::with_transition(
            NavigationEvent::Push {
                route: TestRoute::Details,
            },
            NavigationTransition::Scale {
                timing: TransitionTiming::PlatformDefault,
            },
        ),
        &defaults(),
        &mut seq,
    )?;
    assert_transition(
        &reduction.transition,
        Kind::Push,
        &NavigationTransition::Scale {
            timing: TransitionTiming::PlatformDefault,
        },
        TransitionDirection::Forward,
    )?;
    Ok(())
}

#[test]
fn route_default_beats_app_wide_default() -> TestResult {
    let state = home_state()?;
    let mut d = defaults();
    d.push = Some(fade());
    let mut seq = 1u64;
    let reduction =
        reduce_navigation_command(&state, push_command(TestRoute::Details), &d, &mut seq)?;
    assert_transition(
        &reduction.transition,
        Kind::Push,
        &slide(SlideDirection::Leading),
        TransitionDirection::Forward,
    )?;
    Ok(())
}

#[test]
fn app_wide_default_beats_built_in_default() -> TestResult {
    let state = home_state()?;
    let mut d = defaults();
    d.push = Some(fade());
    let mut seq = 1u64;
    let reduction =
        reduce_navigation_command(&state, push_command(TestRoute::Other), &d, &mut seq)?;
    assert_transition(
        &reduction.transition,
        Kind::Push,
        &fade(),
        TransitionDirection::Forward,
    )?;
    Ok(())
}

#[test]
fn per_command_override_beats_app_wide_default() -> TestResult {
    let state = home_state()?;
    let mut d = defaults();
    d.push = Some(fade());
    let mut seq = 1u64;
    let reduction = reduce_navigation_command(
        &state,
        NavigationCommand::with_transition(
            NavigationEvent::Push {
                route: TestRoute::Other,
            },
            slide(SlideDirection::Down),
        ),
        &d,
        &mut seq,
    )?;
    assert_transition(
        &reduction.transition,
        Kind::Push,
        &slide(SlideDirection::Down),
        TransitionDirection::Forward,
    )?;
    Ok(())
}

#[test]
fn deep_link_resolve_ignores_route_and_app_defaults() -> TestResult {
    let mut d = defaults();
    d.push = Some(fade());
    let mut seq = 1u64;
    let resolved = resolve_navigation_transition(
        Kind::DeepLink,
        Some(&TestRoute::Details),
        None,
        None,
        &d,
        None,
        &mut seq,
    )?;
    assert_eq!(resolved.transition, NavigationTransition::None);
    assert_eq!(resolved.direction, TransitionDirection::Neutral);
    Ok(())
}

#[test]
fn present_modal_route_default_applies() -> TestResult {
    let state = home_state()?;
    let mut seq = 1u64;
    let reduction = reduce_navigation_command(
        &state,
        NavigationCommand::new(NavigationEvent::PresentModal {
            route: TestRoute::Details,
            presentation: ModalPresentation::Sheet,
        }),
        &defaults(),
        &mut seq,
    )?;
    assert_transition(
        &reduction.transition,
        Kind::PresentModal,
        &slide(SlideDirection::Up),
        TransitionDirection::Forward,
    )?;
    Ok(())
}

// 3. Variants & validation

#[test]
fn all_transition_variants_validate() -> TestResult {
    let variants = vec![
        NavigationTransition::PlatformDefault,
        NavigationTransition::None,
        slide(SlideDirection::Leading),
        slide(SlideDirection::Trailing),
        slide(SlideDirection::Up),
        slide(SlideDirection::Down),
        fade(),
        NavigationTransition::Scale {
            timing: TransitionTiming::PlatformDefault,
        },
        NavigationTransition::Zoom {
            element_key: "hero".to_owned(),
            timing: TransitionTiming::PlatformDefault,
        },
        NavigationTransition::Custom {
            name: "custom".to_owned(),
            fallback: aid_mvvm_router::BuiltInTransition::Fade,
            timing: TransitionTiming::PlatformDefault,
        },
    ];
    for variant in &variants {
        variant.validate()?;
    }
    Ok(())
}

#[test]
fn all_timing_variants_validate() -> TestResult {
    duration(100, TransitionEasing::Linear).validate()?;
    duration(5000, TransitionEasing::EaseInOut).validate()?;
    TransitionTiming::Spring {
        response_ms: 300,
        damping_ratio_bps: 10000,
    }
    .validate()?;
    TransitionTiming::PlatformDefault.validate()?;
    Ok(())
}

#[test]
fn zoom_empty_or_whitespace_element_key_is_rejected() -> TestResult {
    for key in ["", "   "] {
        match (NavigationTransition::Zoom {
            element_key: key.to_owned(),
            timing: TransitionTiming::PlatformDefault,
        })
        .validate()
        {
            Err(RouterError::EmptyTransitionElementKey) => {}
            other => {
                return Err(format!("expected EmptyTransitionElementKey, got {other:?}").into());
            }
        }
    }
    Ok(())
}

#[test]
fn custom_empty_or_whitespace_name_is_rejected() -> TestResult {
    for name in ["", "  "] {
        match (NavigationTransition::Custom {
            name: name.to_owned(),
            fallback: aid_mvvm_router::BuiltInTransition::Fade,
            timing: TransitionTiming::PlatformDefault,
        })
        .validate()
        {
            Err(RouterError::EmptyCustomTransitionName) => {}
            other => {
                return Err(format!("expected EmptyCustomTransitionName, got {other:?}").into());
            }
        }
    }
    Ok(())
}

#[test]
fn invalid_duration_timing_is_rejected() -> TestResult {
    for ms in [0u32, 5001] {
        match duration(ms, TransitionEasing::Linear).validate() {
            Err(RouterError::InvalidTransitionTiming { .. }) => {}
            other => {
                return Err(
                    format!("expected InvalidTransitionTiming for {ms}, got {other:?}").into(),
                );
            }
        }
    }
    Ok(())
}

#[test]
fn invalid_spring_timing_is_rejected() -> TestResult {
    let cases = [
        TransitionTiming::Spring {
            response_ms: 0,
            damping_ratio_bps: 10000,
        },
        TransitionTiming::Spring {
            response_ms: 300,
            damping_ratio_bps: 0,
        },
        TransitionTiming::Spring {
            response_ms: 300,
            damping_ratio_bps: 20001,
        },
        TransitionTiming::Spring {
            response_ms: 5001,
            damping_ratio_bps: 10000,
        },
    ];
    for timing in &cases {
        match timing.validate() {
            Err(RouterError::InvalidTransitionTiming { .. }) => {}
            other => return Err(format!("expected InvalidTransitionTiming, got {other:?}").into()),
        }
    }
    Ok(())
}

#[test]
fn invalid_transition_in_command_is_rejected() -> TestResult {
    let state = home_state()?;
    let mut seq = 1u64;
    let result = reduce_navigation_command(
        &state,
        NavigationCommand::with_transition(
            NavigationEvent::Push {
                route: TestRoute::Other,
            },
            NavigationTransition::Zoom {
                element_key: String::new(),
                timing: TransitionTiming::PlatformDefault,
            },
        ),
        &defaults(),
        &mut seq,
    );
    match result {
        Err(RouterError::EmptyTransitionElementKey) => {
            assert_eq!(seq, 1);
            Ok(())
        }
        other => Err(format!("expected EmptyTransitionElementKey, got {other:?}").into()),
    }
}

// 4. ModalPresentation

#[test]
fn all_modal_presentations_validate() -> TestResult {
    ModalPresentation::Sheet.validate()?;
    ModalPresentation::FullScreen.validate()?;
    ModalPresentation::Alert.validate()?;
    (ModalPresentation::ConfiguredSheet {
        detents: vec![
            aid_mvvm_router::SheetDetent::Medium,
            aid_mvvm_router::SheetDetent::Large,
            aid_mvvm_router::SheetDetent::Fraction { basis_points: 5000 },
            aid_mvvm_router::SheetDetent::FixedHeight { points: 200 },
        ],
        interactive_dismiss: true,
    })
    .validate()?;
    (ModalPresentation::Popover {
        anchor_key: "anchor".to_owned(),
        adaptive_fallback: aid_mvvm_router::PopoverFallback::Sheet,
    })
    .validate()?;
    Ok(())
}

#[test]
fn empty_sheet_detents_is_rejected() -> TestResult {
    match (ModalPresentation::ConfiguredSheet {
        detents: Vec::new(),
        interactive_dismiss: false,
    })
    .validate()
    {
        Err(RouterError::EmptySheetDetents) => Ok(()),
        other => Err(format!("expected EmptySheetDetents, got {other:?}").into()),
    }
}

#[test]
fn invalid_sheet_detents_are_rejected() -> TestResult {
    for detent in [
        aid_mvvm_router::SheetDetent::Fraction { basis_points: 0 },
        aid_mvvm_router::SheetDetent::Fraction {
            basis_points: 10001,
        },
        aid_mvvm_router::SheetDetent::FixedHeight { points: 0 },
    ] {
        match detent.validate() {
            Err(RouterError::InvalidSheetDetent { .. }) => {}
            other => return Err(format!("expected InvalidSheetDetent, got {other:?}").into()),
        }
    }
    Ok(())
}

#[test]
fn empty_popover_anchor_key_is_rejected() -> TestResult {
    match (ModalPresentation::Popover {
        anchor_key: " ".to_owned(),
        adaptive_fallback: aid_mvvm_router::PopoverFallback::Sheet,
    })
    .validate()
    {
        Err(RouterError::EmptyPopoverAnchorKey) => Ok(()),
        other => Err(format!("expected EmptyPopoverAnchorKey, got {other:?}").into()),
    }
}

#[test]
fn modal_presentation_json_backward_compatibility() -> TestResult {
    let sheet: ModalPresentation = serde_json::from_str(r#"{"kind":"sheet"}"#)?;
    assert_eq!(sheet, ModalPresentation::Sheet);
    let full: ModalPresentation = serde_json::from_str(r#"{"kind":"full_screen"}"#)?;
    assert_eq!(full, ModalPresentation::FullScreen);
    Ok(())
}

#[test]
fn navigation_command_missing_transition_deserializes_to_none() -> TestResult {
    let json = r#"{"event":{"kind":"push","route":{"path":"/home","params":[]}}}"#;
    let command: NavigationCommand<SerializedRoute> = serde_json::from_str(json)?;
    assert_eq!(command.transition, None);
    Ok(())
}

// 5. Sequence / no-op / rejected

#[test]
fn sequence_ids_are_monotonic() -> TestResult {
    let state = home_state()?;
    let mut seq = 1u64;
    let first = reduce_navigation_command(
        &state,
        push_command(TestRoute::Other),
        &defaults(),
        &mut seq,
    )?;
    let second = reduce_navigation_command(
        &first.state,
        push_command(TestRoute::Settings),
        &defaults(),
        &mut seq,
    )?;
    let third = reduce_navigation_command(
        &second.state,
        NavigationCommand::new(NavigationEvent::Pop),
        &defaults(),
        &mut seq,
    )?;
    match (&first.transition, &second.transition, &third.transition) {
        (Some(a), Some(b), Some(c)) => {
            assert_eq!(a.sequence_id, 1);
            assert_eq!(b.sequence_id, 2);
            assert_eq!(c.sequence_id, 3);
            Ok(())
        }
        _ => Err("expected three transitions".into()),
    }
}

#[test]
fn pop_to_root_at_root_is_no_op_and_does_not_advance_sequence() -> TestResult {
    let state = home_state()?;
    let mut seq = 1u64;
    let reduction = reduce_navigation_command(
        &state,
        NavigationCommand::new(NavigationEvent::PopToRoot),
        &defaults(),
        &mut seq,
    )?;
    assert_no_transition(&reduction.transition)?;
    assert_eq!(seq, 1);
    Ok(())
}

#[test]
fn pop_to_depth_at_current_depth_is_no_op() -> TestResult {
    let state = home_state()?;
    let mut seq = 1u64;
    let reduction = reduce_navigation_command(
        &state,
        NavigationCommand::new(NavigationEvent::PopToDepth { depth: 1 }),
        &defaults(),
        &mut seq,
    )?;
    assert_no_transition(&reduction.transition)?;
    assert_eq!(seq, 1);
    Ok(())
}

#[test]
fn switch_tab_to_active_tab_is_no_op() -> TestResult {
    let state = NavigationState::with_tabs(
        vec![
            (TabId::new("a")?, TestRoute::Home),
            (TabId::new("b")?, TestRoute::Details),
        ],
        TabId::new("a")?,
    )?;
    let mut seq = 1u64;
    let reduction = reduce_navigation_command(
        &state,
        NavigationCommand::new(NavigationEvent::SwitchTab {
            tab_id: TabId::new("a")?,
        }),
        &defaults(),
        &mut seq,
    )?;
    assert_no_transition(&reduction.transition)?;
    assert_eq!(seq, 1);
    Ok(())
}

#[test]
fn pop_at_root_is_rejected_and_does_not_advance_sequence() -> TestResult {
    let state = home_state()?;
    let mut seq = 1u64;
    match reduce_navigation_command(
        &state,
        NavigationCommand::new(NavigationEvent::Pop),
        &defaults(),
        &mut seq,
    ) {
        Err(_) => {
            assert_eq!(seq, 1);
            Ok(())
        }
        Ok(_) => Err("expected Pop at root to fail".into()),
    }
}

#[test]
fn dismiss_modal_without_modal_is_rejected_and_does_not_advance_sequence() -> TestResult {
    let state = home_state()?;
    let mut seq = 1u64;
    match reduce_navigation_command(
        &state,
        NavigationCommand::new(NavigationEvent::DismissModal),
        &defaults(),
        &mut seq,
    ) {
        Err(RouterError::NoModalToDismiss) => {
            assert_eq!(seq, 1);
            Ok(())
        }
        other => Err(format!("expected NoModalToDismiss, got {other:?}").into()),
    }
}

// 6. Reduced motion

#[test]
fn reduced_motion_false_preserves_transition() -> TestResult {
    let transition = slide(SlideDirection::Leading);
    assert_eq!(
        resolve_reduced_motion(transition.clone(), false)?,
        transition
    );
    Ok(())
}

#[test]
fn reduced_motion_true_keeps_none() -> TestResult {
    assert_eq!(
        resolve_reduced_motion(NavigationTransition::None, true)?,
        NavigationTransition::None
    );
    Ok(())
}

#[test]
fn reduced_motion_true_converts_variants_to_short_fade() -> TestResult {
    let variants = vec![
        NavigationTransition::PlatformDefault,
        slide(SlideDirection::Leading),
        NavigationTransition::Fade {
            timing: duration(400, TransitionEasing::EaseInOut),
        },
        NavigationTransition::Fade {
            timing: TransitionTiming::PlatformDefault,
        },
        NavigationTransition::Scale {
            timing: TransitionTiming::PlatformDefault,
        },
        NavigationTransition::Zoom {
            element_key: "hero".to_owned(),
            timing: TransitionTiming::PlatformDefault,
        },
        NavigationTransition::Custom {
            name: "c".to_owned(),
            fallback: aid_mvvm_router::BuiltInTransition::Fade,
            timing: TransitionTiming::PlatformDefault,
        },
    ];
    for variant in variants {
        match resolve_reduced_motion(variant, true)? {
            NavigationTransition::Fade {
                timing: TransitionTiming::Duration { duration_ms, .. },
            } => {
                assert!(duration_ms <= 150);
            }
            other => return Err(format!("expected short Fade, got {other:?}").into()),
        }
    }
    Ok(())
}

#[test]
fn reduced_motion_true_keeps_short_fade_duration_and_easing() -> TestResult {
    let transition = NavigationTransition::Fade {
        timing: duration(100, TransitionEasing::Linear),
    };
    match resolve_reduced_motion(transition, true)? {
        NavigationTransition::Fade {
            timing:
                TransitionTiming::Duration {
                    duration_ms,
                    easing,
                },
        } => {
            assert_eq!(duration_ms, 100);
            assert_eq!(easing, TransitionEasing::Linear);
            Ok(())
        }
        other => Err(format!("expected short Fade preserved, got {other:?}").into()),
    }
}

#[test]
fn reduced_motion_resolver_rejects_invalid_transition() -> TestResult {
    match resolve_reduced_motion(
        NavigationTransition::Zoom {
            element_key: String::new(),
            timing: TransitionTiming::PlatformDefault,
        },
        true,
    ) {
        Err(RouterError::EmptyTransitionElementKey) => Ok(()),
        other => Err(format!("expected EmptyTransitionElementKey, got {other:?}").into()),
    }
}

#[test]
fn resolve_transition_for_reduced_motion_applies_to_resolved() -> TestResult {
    let mut seq = 1u64;
    let resolved = resolve_navigation_transition::<TestRoute>(
        Kind::Push,
        None,
        Some(&slide(SlideDirection::Leading)),
        None,
        &defaults(),
        None,
        &mut seq,
    )?;
    let unchanged = resolve_transition_for_reduced_motion(resolved.clone(), false)?;
    assert_eq!(unchanged.transition, slide(SlideDirection::Leading));
    let reduced = resolve_transition_for_reduced_motion(resolved, true)?;
    match reduced.transition {
        NavigationTransition::Fade {
            timing: TransitionTiming::Duration { duration_ms, .. },
        } => {
            assert!(duration_ms <= 150);
            Ok(())
        }
        other => Err(format!("expected Fade, got {other:?}").into()),
    }
}

// 7. CoordinatorTree

struct PushHandler;
impl CoordinatorHandler<TestRoute> for PushHandler {
    fn handle_route(
        &mut self,
        _id: &CoordinatorId,
        route: &TestRoute,
        _state: &NavigationState<TestRoute>,
    ) -> Result<CoordinatorAction<TestRoute>, aid_mvvm_router::CoordinatorError> {
        Ok(CoordinatorAction::Navigate(vec![NavigationEvent::Push {
            route: route.clone(),
        }]))
    }
}

struct ForwardHandler;
impl CoordinatorHandler<TestRoute> for ForwardHandler {
    fn handle_route(
        &mut self,
        _id: &CoordinatorId,
        _route: &TestRoute,
        _state: &NavigationState<TestRoute>,
    ) -> Result<CoordinatorAction<TestRoute>, aid_mvvm_router::CoordinatorError> {
        Ok(CoordinatorAction::ForwardToParent)
    }
}

struct StartChildHandler;
impl CoordinatorHandler<TestRoute> for StartChildHandler {
    fn handle_route(
        &mut self,
        _id: &CoordinatorId,
        _route: &TestRoute,
        _state: &NavigationState<TestRoute>,
    ) -> Result<CoordinatorAction<TestRoute>, aid_mvvm_router::CoordinatorError> {
        Ok(CoordinatorAction::StartChild {
            child_id: CoordinatorId::new("child-1")?,
            events: vec![NavigationEvent::Push {
                route: TestRoute::Details,
            }],
        })
    }
}

struct FinishHandler;
impl CoordinatorHandler<TestRoute> for FinishHandler {
    fn handle_route(
        &mut self,
        _id: &CoordinatorId,
        _route: &TestRoute,
        _state: &NavigationState<TestRoute>,
    ) -> Result<CoordinatorAction<TestRoute>, aid_mvvm_router::CoordinatorError> {
        Ok(CoordinatorAction::Finish {
            reason: CoordinatorFinishReason::Completed,
            events: vec![NavigationEvent::Pop],
        })
    }
}

struct AllowGuard;
impl NavigationGuard<TestRoute> for AllowGuard {
    fn evaluate(
        &self,
        _id: &CoordinatorId,
        _route: &TestRoute,
        _state: &NavigationState<TestRoute>,
    ) -> NavigationGuardDecision<TestRoute> {
        NavigationGuardDecision::Allow
    }
}

struct RedirectGuard;
impl NavigationGuard<TestRoute> for RedirectGuard {
    fn evaluate(
        &self,
        _id: &CoordinatorId,
        route: &TestRoute,
        _state: &NavigationState<TestRoute>,
    ) -> NavigationGuardDecision<TestRoute> {
        match route {
            TestRoute::Details => NavigationGuardDecision::Redirect {
                destination: TestRoute::Settings,
            },
            _ => NavigationGuardDecision::Allow,
        }
    }
}

struct DenyGuard;
impl NavigationGuard<TestRoute> for DenyGuard {
    fn evaluate(
        &self,
        _id: &CoordinatorId,
        route: &TestRoute,
        _state: &NavigationState<TestRoute>,
    ) -> NavigationGuardDecision<TestRoute> {
        match route {
            TestRoute::Details => NavigationGuardDecision::Deny {
                reason: "denied".to_owned(),
            },
            _ => NavigationGuardDecision::Allow,
        }
    }
}

fn coordinator_tree() -> TreeResult {
    Ok(CoordinatorTree::new(
        CoordinatorId::new("root")?,
        NavigationState::with_root(TestRoute::Home),
    )?)
}

#[test]
fn coordinator_apply_event_emits_transition() -> TestResult {
    let mut tree = coordinator_tree()?;
    tree.apply_event(NavigationEvent::Push {
        route: TestRoute::Other,
    })?;
    match tree.last_transition() {
        Some(resolved) => {
            assert_eq!(resolved.kind, Kind::Push);
            assert_eq!(resolved.transition, NavigationTransition::PlatformDefault);
            Ok(())
        }
        None => Err("expected last_transition".into()),
    }
}

#[test]
fn coordinator_apply_command_uses_override() -> TestResult {
    let mut tree = coordinator_tree()?;
    let resolved = tree.apply_command(NavigationCommand::with_transition(
        NavigationEvent::Push {
            route: TestRoute::Other,
        },
        fade(),
    ))?;
    match resolved {
        Some(r) => {
            assert_eq!(r.transition, fade());
            Ok(())
        }
        None => Err("expected resolved transition".into()),
    }
}

#[test]
fn coordinator_start_child_emits_transition() -> TestResult {
    let mut tree = coordinator_tree()?;
    let mut handler = PushHandler;
    tree.start_child(
        &CoordinatorId::new("root")?,
        CoordinatorId::new("child-1")?,
        vec![NavigationEvent::Push {
            route: TestRoute::Other,
        }],
        &mut handler,
    )?;
    match tree.last_transition() {
        Some(r) => {
            assert_eq!(r.kind, Kind::Push);
            Ok(())
        }
        None => Err("expected last_transition".into()),
    }
}

#[test]
fn coordinator_finish_emits_transition() -> TestResult {
    let mut tree = coordinator_tree()?;
    let mut handler = PushHandler;
    tree.start_child(
        &CoordinatorId::new("root")?,
        CoordinatorId::new("child-1")?,
        vec![NavigationEvent::Push {
            route: TestRoute::Other,
        }],
        &mut handler,
    )?;
    tree.finish(
        &CoordinatorId::new("child-1")?,
        CoordinatorFinishReason::Completed,
        vec![NavigationEvent::Pop],
        &mut handler,
    )?;
    match tree.last_transition() {
        Some(r) => {
            assert_eq!(r.kind, Kind::Pop);
            Ok(())
        }
        None => Err("expected last_transition".into()),
    }
}

#[test]
fn coordinator_route_emits_transition() -> TestResult {
    let mut tree = coordinator_tree()?;
    let mut handler = PushHandler;
    tree.route(&CoordinatorId::new("root")?, TestRoute::Other, &mut handler)?;
    match tree.last_transition() {
        Some(r) => {
            assert_eq!(r.kind, Kind::Push);
            Ok(())
        }
        None => Err("expected last_transition".into()),
    }
}

#[test]
fn coordinator_route_with_transition_uses_override() -> TestResult {
    let mut tree = coordinator_tree()?;
    let mut handler = PushHandler;
    tree.route_with_transition(
        &CoordinatorId::new("root")?,
        TestRoute::Other,
        &mut handler,
        Some(fade()),
    )?;
    match tree.last_transition() {
        Some(r) => {
            assert_eq!(r.transition, fade());
            Ok(())
        }
        None => Err("expected last_transition".into()),
    }
}

#[test]
fn coordinator_route_guarded_allow_emits_transition() -> TestResult {
    let mut tree = coordinator_tree()?;
    let mut handler = PushHandler;
    let guard = AllowGuard;
    tree.route_guarded(
        &CoordinatorId::new("root")?,
        TestRoute::Other,
        &mut handler,
        &[&guard],
    )?;
    assert!(tree.last_transition().is_some());
    Ok(())
}

#[test]
fn coordinator_route_guarded_redirect_emits_transition_for_destination() -> TestResult {
    let mut tree = coordinator_tree()?;
    let mut handler = PushHandler;
    let guard = RedirectGuard;
    tree.route_guarded(
        &CoordinatorId::new("root")?,
        TestRoute::Details,
        &mut handler,
        &[&guard],
    )?;
    match tree.last_transition() {
        Some(r) => {
            assert_eq!(r.kind, Kind::Push);
            Ok(())
        }
        None => Err("expected last_transition".into()),
    }
}

#[test]
fn coordinator_route_guarded_deny_emits_no_new_transition() -> TestResult {
    let mut tree = coordinator_tree()?;
    let mut handler = PushHandler;
    let guard = DenyGuard;
    let result = tree.route_guarded(
        &CoordinatorId::new("root")?,
        TestRoute::Details,
        &mut handler,
        &[&guard],
    );
    match result {
        Err(_) => {
            assert!(tree.last_transition().is_none());
            Ok(())
        }
        Ok(_) => Err("expected guard deny to fail".into()),
    }
}

#[test]
fn coordinator_route_deep_link_emits_deep_link_none() -> TestResult {
    let mut tree = coordinator_tree()?;
    let mut handler = PushHandler;
    tree.route_deep_link(&CoordinatorId::new("root")?, "/details", &mut handler, &[])?;
    match tree.last_transition() {
        Some(r) => {
            assert_eq!(r.kind, Kind::DeepLink);
            assert_eq!(r.transition, NavigationTransition::None);
            Ok(())
        }
        None => Err("expected last_transition".into()),
    }
}

#[test]
fn coordinator_set_transition_defaults_validates_and_applies() -> TestResult {
    let mut tree = coordinator_tree()?;
    let mut d = defaults();
    d.push = Some(fade());
    tree.set_transition_defaults(d)?;
    tree.apply_event(NavigationEvent::Push {
        route: TestRoute::Other,
    })?;
    match tree.last_transition() {
        Some(r) => {
            assert_eq!(r.transition, fade());
            Ok(())
        }
        None => Err("expected last_transition".into()),
    }
}

#[test]
fn coordinator_set_transition_defaults_rejects_invalid() -> TestResult {
    let mut tree = coordinator_tree()?;
    let mut d = defaults();
    d.push = Some(NavigationTransition::Zoom {
        element_key: String::new(),
        timing: TransitionTiming::PlatformDefault,
    });
    match tree.set_transition_defaults(d) {
        Err(_) => Ok(()),
        Ok(()) => Err("expected invalid defaults to fail".into()),
    }
}

#[test]
fn coordinator_route_forward_to_parent_at_root_is_unhandled() -> TestResult {
    let mut tree = coordinator_tree()?;
    let mut handler = ForwardHandler;
    match tree.route(&CoordinatorId::new("root")?, TestRoute::Other, &mut handler) {
        Err(_) => Ok(()),
        Ok(_) => Err("expected unhandled route".into()),
    }
}

#[test]
fn coordinator_route_start_child_action() -> TestResult {
    let mut tree = coordinator_tree()?;
    let mut handler = StartChildHandler;
    tree.route(&CoordinatorId::new("root")?, TestRoute::Other, &mut handler)?;
    assert!(tree.coordinator(&CoordinatorId::new("child-1")?).is_some());
    Ok(())
}

#[test]
fn coordinator_route_finish_action() -> TestResult {
    let mut tree = coordinator_tree()?;
    let mut handler = PushHandler;
    tree.start_child(
        &CoordinatorId::new("root")?,
        CoordinatorId::new("child-1")?,
        vec![NavigationEvent::Push {
            route: TestRoute::Other,
        }],
        &mut handler,
    )?;
    let mut finish_handler = FinishHandler;
    tree.route(
        &CoordinatorId::new("child-1")?,
        TestRoute::Other,
        &mut finish_handler,
    )?;
    assert!(tree.coordinator(&CoordinatorId::new("child-1")?).is_none());
    Ok(())
}

// 8. TabWorkspace

#[test]
fn tab_workspace_open_emits_document_tab_open() -> TestResult {
    let ws = workspace()?;
    let mut seq = 1u64;
    let reduction = reduce_tab_workspace_command(
        &ws,
        TabWorkspaceCommand::new(TabWorkspaceEvent::Open {
            tab_id: TabId::new("second")?,
            title: "Second".to_owned(),
            root: TestRoute::Details,
            placement: TabPlacement::End,
        }),
        &defaults(),
        &mut seq,
    )?;
    assert_transition(
        &reduction.transition,
        Kind::DocumentTabOpen,
        &NavigationTransition::PlatformDefault,
        TransitionDirection::Forward,
    )?;
    Ok(())
}

#[test]
fn tab_workspace_close_emits_document_tab_close_reverse() -> TestResult {
    let ws = workspace_with_second()?;
    let mut seq = 1u64;
    let reduction = reduce_tab_workspace_command(
        &ws,
        TabWorkspaceCommand::new(TabWorkspaceEvent::Close {
            tab_id: TabId::new("second")?,
        }),
        &defaults(),
        &mut seq,
    )?;
    assert_transition(
        &reduction.transition,
        Kind::DocumentTabClose,
        &NavigationTransition::PlatformDefault,
        TransitionDirection::Reverse,
    )?;
    Ok(())
}

#[test]
fn tab_workspace_close_others_emits_document_tab_close() -> TestResult {
    let ws = workspace_with_second()?;
    let mut seq = 1u64;
    let reduction = reduce_tab_workspace_command(
        &ws,
        TabWorkspaceCommand::new(TabWorkspaceEvent::CloseOthers {
            tab_id: TabId::new("home")?,
        }),
        &defaults(),
        &mut seq,
    )?;
    match &reduction.transition {
        Some(r) => {
            assert_eq!(r.kind, Kind::DocumentTabClose);
            Ok(())
        }
        None => Err("expected transition".into()),
    }
}

#[test]
fn tab_workspace_reorder_emits_document_tab_reorder() -> TestResult {
    let mut ws = workspace_with_second()?;
    let reduction = reduce_tab_workspace_command(
        &ws,
        TabWorkspaceCommand::new(TabWorkspaceEvent::Open {
            tab_id: TabId::new("third")?,
            title: "Third".to_owned(),
            root: TestRoute::Settings,
            placement: TabPlacement::End,
        }),
        &defaults(),
        &mut 1u64,
    )?;
    ws = reduction.state;
    let mut seq = 1u64;
    let reduction = reduce_tab_workspace_command(
        &ws,
        TabWorkspaceCommand::new(TabWorkspaceEvent::Reorder {
            tab_id: TabId::new("third")?,
            to_index: 1,
        }),
        &defaults(),
        &mut seq,
    )?;
    match &reduction.transition {
        Some(r) => {
            assert_eq!(r.kind, Kind::DocumentTabReorder);
            Ok(())
        }
        None => Err("expected transition".into()),
    }
}

#[test]
fn tab_workspace_select_emits_document_tab_select_none() -> TestResult {
    let ws = workspace_with_second()?;
    let mut seq = 1u64;
    let reduction = reduce_tab_workspace_command(
        &ws,
        TabWorkspaceCommand::new(TabWorkspaceEvent::Select {
            tab_id: TabId::new("home")?,
        }),
        &defaults(),
        &mut seq,
    )?;
    assert_transition(
        &reduction.transition,
        Kind::DocumentTabSelect,
        &NavigationTransition::None,
        TransitionDirection::Neutral,
    )?;
    Ok(())
}

#[test]
fn tab_workspace_select_next_and_previous_emit_select() -> TestResult {
    let ws = workspace_with_second()?;
    let mut seq = 1u64;
    let next = reduce_tab_workspace_command(
        &ws,
        TabWorkspaceCommand::new(TabWorkspaceEvent::SelectNext),
        &defaults(),
        &mut seq,
    )?;
    assert!(matches!(&next.transition, Some(r) if r.kind == Kind::DocumentTabSelect));
    let mut seq2 = 1u64;
    let prev = reduce_tab_workspace_command(
        &ws,
        TabWorkspaceCommand::new(TabWorkspaceEvent::SelectPrevious),
        &defaults(),
        &mut seq2,
    )?;
    assert!(matches!(&prev.transition, Some(r) if r.kind == Kind::DocumentTabSelect));
    Ok(())
}

#[test]
fn tab_workspace_navigate_delegates_to_inner_transition() -> TestResult {
    let ws = workspace()?;
    let mut seq = 1u64;
    let reduction = reduce_tab_workspace_command(
        &ws,
        TabWorkspaceCommand::new(TabWorkspaceEvent::Navigate {
            event: NavigationEvent::Push {
                route: TestRoute::Details,
            },
        }),
        &defaults(),
        &mut seq,
    )?;
    assert_transition(
        &reduction.transition,
        Kind::Push,
        &slide(SlideDirection::Leading),
        TransitionDirection::Forward,
    )?;
    Ok(())
}

#[test]
fn tab_workspace_open_deep_link_emits_deep_link_none() -> TestResult {
    let ws = workspace()?;
    let mut seq = 1u64;
    let reduction = reduce_tab_workspace_command(
        &ws,
        TabWorkspaceCommand::new(TabWorkspaceEvent::OpenDeepLink {
            tab_id: TabId::new("dl")?,
            title: "DL".to_owned(),
            route: TestRoute::Details,
            policy: DeepLinkTabPolicy::OpenNew,
            placement: TabPlacement::End,
        }),
        &defaults(),
        &mut seq,
    )?;
    assert_transition(
        &reduction.transition,
        Kind::DeepLink,
        &NavigationTransition::None,
        TransitionDirection::Neutral,
    )?;
    Ok(())
}

#[test]
fn tab_workspace_restore_emits_restore_none() -> TestResult {
    let ws = workspace()?;
    let restored = workspace_with_second()?;
    let mut seq = 1u64;
    let reduction = reduce_tab_workspace_command(
        &ws,
        TabWorkspaceCommand::new(TabWorkspaceEvent::Restore {
            workspace: restored,
        }),
        &defaults(),
        &mut seq,
    )?;
    assert_transition(
        &reduction.transition,
        Kind::Restore,
        &NavigationTransition::None,
        TransitionDirection::Neutral,
    )?;
    Ok(())
}

#[test]
fn tab_workspace_track_and_complete_effect_emit_no_transition() -> TestResult {
    let ws = workspace()?;
    let mut seq = 1u64;
    let tracked = reduce_tab_workspace_command(
        &ws,
        TabWorkspaceCommand::new(TabWorkspaceEvent::TrackEffect {
            tab_id: TabId::new("home")?,
            effect_id: EffectId::new("effect-1")?,
        }),
        &defaults(),
        &mut seq,
    )?;
    assert_no_transition(&tracked.transition)?;
    assert_eq!(seq, 1);
    let completed = reduce_tab_workspace_command(
        &tracked.state,
        TabWorkspaceCommand::new(TabWorkspaceEvent::CompleteEffect {
            effect_id: EffectId::new("effect-1")?,
        }),
        &defaults(),
        &mut seq,
    )?;
    assert_no_transition(&completed.transition)?;
    assert_eq!(seq, 1);
    Ok(())
}

#[test]
fn serialized_navigation_command_emits_transition() -> TestResult {
    let state: SerializedNavigationState =
        NavigationState::with_root(SerializedRoute::from_path("/home")?).into();
    let mut seq = 1u64;
    let outcome = reduce_serialized_navigation_command(
        state,
        SerializedNavigationCommand {
            event: SerializedNavigationEvent::Push {
                route: SerializedRoute::from_path("/details")?,
            },
            transition: None,
        },
        &defaults(),
        &mut seq,
    )?;
    match &outcome.transition {
        Some(r) => {
            assert_eq!(r.kind, Kind::Push);
            Ok(())
        }
        None => Err("expected transition".into()),
    }
}

#[test]
fn serialized_tab_workspace_command_emits_transition() -> TestResult {
    let state: SerializedTabWorkspace = TabWorkspace::with_pinned_home(
        TabId::new("home")?,
        "Home".to_owned(),
        SerializedRoute::from_path("/home")?,
    )
    .into();
    let mut seq = 1u64;
    let outcome = reduce_serialized_tab_workspace_command(
        state,
        SerializedTabWorkspaceCommand {
            event: SerializedTabWorkspaceEvent::Open {
                tab_id: TabId::new("second")?,
                title: "Second".to_owned(),
                root: SerializedRoute::from_path("/details")?,
                placement: TabPlacement::End,
            },
            transition: None,
        },
        &defaults(),
        &mut seq,
    )?;
    match &outcome.transition {
        Some(r) => {
            assert_eq!(r.kind, Kind::DocumentTabOpen);
            Ok(())
        }
        None => Err("expected transition".into()),
    }
}

#[test]
fn tab_workspace_json_round_trip_persists_no_transient_state() -> TestResult {
    let ws = workspace_with_second()?;
    let json = ws.to_json()?;
    assert!(json.contains("\"tabs\""));
    assert!(json.contains("\"active_tab\""));
    assert!(!json.contains("last_transition"));
    assert!(!json.contains("sequence_id"));
    let restored = TabWorkspace::<TestRoute>::from_json(&json)?;
    assert_eq!(restored, ws);
    Ok(())
}

#[test]
fn document_tab_new_has_no_outstanding_effects() -> TestResult {
    let tab = DocumentTab::new(
        TabId::new("x")?,
        "X".to_owned(),
        NavigationState::with_root(TestRoute::Home),
    );
    assert!(tab.outstanding_effects.is_empty());
    assert!(!tab.pinned);
    Ok(())
}
