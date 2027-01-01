#![cfg(not(target_arch = "wasm32"))]

use std::path::PathBuf;

use aid_mvvm_core::testing::{
    GoldenInput, GoldenReplayError, GoldenSequence, parse_golden_sequence, record_golden_sequence,
    replay_golden_sequence, update_golden_file, verify_golden_file,
};
use aid_mvvm_core::{Reducer, Transition};
use aid_mvvm_router::reducer::reduce_navigation;
use aid_mvvm_router::{
    ModalPresentation, NavigationEvent, NavigationState, RouterEffect, RouterError, RouterReducer,
    SerializedRoute, TabId,
};

type NavigationGoldenSequence = GoldenSequence<
    NavigationState<SerializedRoute>,
    NavigationEvent<SerializedRoute>,
    RouterEffect,
    String,
    RouterError,
>;

fn next_navigation(
    _current: &String,
    state: &NavigationState<SerializedRoute>,
    _effects: &[RouterEffect],
) -> String {
    match state.active_route() {
        Ok(route) => route.path.clone(),
        Err(_) => "<invalid navigation>".to_string(),
    }
}

struct GuardedRouterReducer;

impl Reducer for GuardedRouterReducer {
    type State = NavigationState<SerializedRoute>;
    type Event = NavigationEvent<SerializedRoute>;
    type Effect = RouterEffect;
    type Error = RouterError;

    fn reduce(
        &self,
        state: &Self::State,
        event: Self::Event,
    ) -> Result<Transition<Self::State, Self::Effect>, Self::Error> {
        let event = match event {
            NavigationEvent::Push { route } if route.path == "/blocked" => {
                return Err(RouterError::UnknownRoute {
                    path: route.path.clone(),
                });
            }
            NavigationEvent::Push { route } if route.path == "/redirect" => NavigationEvent::Push {
                route: SerializedRoute::from_path("/redirect-target")?,
            },
            other => other,
        };
        let next = reduce_navigation(state, event)?;
        Ok(Transition::new(next, Vec::new()))
    }
}

fn fixture_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("fixtures/golden/navigation_sequence.json")
}

fn deep_link_stack_fixture_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("fixtures/golden/deep_link_stack_sequence.json")
}

fn input(
    label: &str,
    event: NavigationEvent<SerializedRoute>,
) -> (
    Option<String>,
    GoldenInput<NavigationEvent<SerializedRoute>>,
) {
    (Some(label.to_string()), GoldenInput::Event { event })
}

fn push(path: &str) -> Result<NavigationEvent<SerializedRoute>, RouterError> {
    Ok(NavigationEvent::Push {
        route: SerializedRoute::from_path(path)?,
    })
}

fn reset(root: &str) -> Result<NavigationEvent<SerializedRoute>, RouterError> {
    Ok(NavigationEvent::Reset {
        root: SerializedRoute::from_path(root)?,
    })
}

fn present_modal(
    path: &str,
    presentation: ModalPresentation,
) -> Result<NavigationEvent<SerializedRoute>, RouterError> {
    Ok(NavigationEvent::PresentModal {
        route: SerializedRoute::from_path(path)?,
        presentation,
    })
}

fn switch_tab(tab_id: &str) -> Result<NavigationEvent<SerializedRoute>, RouterError> {
    Ok(NavigationEvent::SwitchTab {
        tab_id: TabId::new(tab_id)?,
    })
}

fn build_navigation_sequence() -> Result<NavigationGoldenSequence, Box<dyn std::error::Error>> {
    let initial = NavigationState::with_tabs(
        vec![
            (TabId::new("home")?, SerializedRoute::from_path("/home")?),
            (TabId::new("feed")?, SerializedRoute::from_path("/feed")?),
        ],
        TabId::new("home")?,
    )?;
    let inputs = vec![
        input("push detail on home", push("/detail")?),
        input("push settings on home", push("/settings")?),
        input("pop to depth 2", NavigationEvent::PopToDepth { depth: 2 }),
        input(
            "present modal",
            present_modal("/modal-root", ModalPresentation::Sheet)?,
        ),
        input("push inside modal", push("/modal-detail")?),
        input("back pops inside modal", NavigationEvent::Back),
        input("back dismisses modal", NavigationEvent::Back),
        input(
            "pop to depth 0 is invalid",
            NavigationEvent::PopToDepth { depth: 0 },
        ),
        input(
            "present modal before switching tab",
            present_modal("/modal-root", ModalPresentation::FullScreen)?,
        ),
        input("switch to feed clears modals", switch_tab("feed")?),
        input("push detail on feed", push("/feed-detail")?),
        input("reset active tab", reset("/reset")?),
    ];
    Ok(record_golden_sequence(
        RouterReducer::<SerializedRoute>::new(),
        "navigation sequence",
        None,
        initial.clone(),
        initial.active_route()?.path.clone(),
        inputs,
        next_navigation,
    ))
}

fn build_deep_link_stack_sequence() -> Result<NavigationGoldenSequence, Box<dyn std::error::Error>>
{
    let initial = NavigationState::with_root(SerializedRoute::from_path("/home")?);
    let inputs = vec![
        input(
            "present modal before deep link",
            present_modal("/modal-root", ModalPresentation::Sheet)?,
        ),
        input(
            "reconstruct 4-level stack with ReplaceStack clearing modal",
            NavigationEvent::ReplaceStack {
                routes: vec![
                    SerializedRoute::from_path("/home")?,
                    SerializedRoute::from_path("/section")?,
                    SerializedRoute::from_path("/detail")?,
                    SerializedRoute::from_path("/destination")?,
                ],
            },
        ),
        input("guard rejection leaves state unchanged", push("/blocked")?),
        input(
            "guard redirect resolves to a valid route",
            push("/redirect")?,
        ),
        input("back pops redirect target", NavigationEvent::Back),
        input("back pops destination", NavigationEvent::Back),
        input("back pops detail", NavigationEvent::Back),
    ];
    Ok(record_golden_sequence(
        GuardedRouterReducer,
        "deep link stack sequence",
        None,
        initial.clone(),
        initial.active_route()?.path.clone(),
        inputs,
        next_navigation,
    ))
}

#[test]
fn replay_deep_link_stack_sequence_fixture_succeeds() -> Result<(), Box<dyn std::error::Error>> {
    verify_golden_file(
        GuardedRouterReducer,
        deep_link_stack_fixture_path(),
        next_navigation,
    )?;
    Ok(())
}

#[test]
fn replay_navigation_sequence_fixture_succeeds() -> Result<(), Box<dyn std::error::Error>> {
    verify_golden_file(
        RouterReducer::<SerializedRoute>::new(),
        fixture_path(),
        next_navigation,
    )?;
    Ok(())
}

#[test]
fn replay_detects_tampered_expected_state() -> Result<(), Box<dyn std::error::Error>> {
    let contents = std::fs::read_to_string(fixture_path())?;
    let mut sequence = parse_golden_sequence::<
        NavigationState<SerializedRoute>,
        NavigationEvent<SerializedRoute>,
        RouterEffect,
        String,
        RouterError,
    >(&contents)?;
    if sequence.steps.is_empty() {
        return Err("expected at least one golden step".into());
    }
    sequence.steps[0].expected.state =
        NavigationState::with_root(SerializedRoute::from_path("/feed")?);
    match replay_golden_sequence(
        RouterReducer::<SerializedRoute>::new(),
        &sequence,
        next_navigation,
    ) {
        Err(GoldenReplayError::StepMismatch { step_index, .. }) => {
            assert_eq!(step_index, 0);
            Ok(())
        }
        Err(other) => Err(format!("expected StepMismatch, got {other:?}").into()),
        Ok(()) => Err("expected replay to fail after tampering".into()),
    }
}

#[test]
#[ignore = "explicit developer command; run via scripts/update-goldens.sh"]
fn update_golden_fixtures() -> Result<(), Box<dyn std::error::Error>> {
    if std::env::var("AID_MVVM_UPDATE_GOLDENS").as_deref() != Ok("1") {
        return Err("AID_MVVM_UPDATE_GOLDENS must be set to 1".into());
    }
    update_golden_file(fixture_path(), &build_navigation_sequence()?)?;
    update_golden_file(
        deep_link_stack_fixture_path(),
        &build_deep_link_stack_sequence()?,
    )?;
    Ok(())
}
