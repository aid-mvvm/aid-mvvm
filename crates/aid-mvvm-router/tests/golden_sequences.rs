#![cfg(not(target_arch = "wasm32"))]

use std::path::PathBuf;

use aid_mvvm_core::testing::{
    GoldenInput, GoldenReplayError, GoldenSequence, parse_golden_sequence, record_golden_sequence,
    replay_golden_sequence, update_golden_file, verify_golden_file,
};
use aid_mvvm_router::{
    ModalPresentation, NavigationEvent, NavigationState, RouterEffect, RouterError, RouterReducer,
    SerializedRoute, TabId,
};

type NavigationGoldenSequence = GoldenSequence<
    NavigationState<SerializedRoute>,
    NavigationEvent<SerializedRoute>,
    RouterEffect,
    NavigationState<SerializedRoute>,
    RouterError,
>;

fn next_navigation(
    _current: &NavigationState<SerializedRoute>,
    state: &NavigationState<SerializedRoute>,
    _effects: &[RouterEffect],
) -> NavigationState<SerializedRoute> {
    state.clone()
}

fn fixture_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("fixtures/golden/navigation_sequence.json")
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

fn replace(path: &str) -> Result<NavigationEvent<SerializedRoute>, RouterError> {
    Ok(NavigationEvent::Replace {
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
        input("pop settings", NavigationEvent::Pop),
        input("replace detail", replace("/replaced")?),
        input("pop to depth 1", NavigationEvent::PopToDepth { depth: 1 }),
        input(
            "pop to depth 0 is invalid",
            NavigationEvent::PopToDepth { depth: 0 },
        ),
        input(
            "pop to depth beyond current depth is invalid",
            NavigationEvent::PopToDepth { depth: 2 },
        ),
        input("push detail again", push("/detail")?),
        input("pop to root", NavigationEvent::PopToRoot),
        input(
            "present modal",
            present_modal("/modal-root", ModalPresentation::Sheet)?,
        ),
        input("push inside modal", push("/modal-detail")?),
        input("push third route inside modal", push("/modal-third")?),
        input("back pops inside modal", NavigationEvent::Back),
        input("back pops to modal root", NavigationEvent::Back),
        input("pop at modal root is invalid", NavigationEvent::Pop),
        input(
            "pop to depth 0 in modal is invalid",
            NavigationEvent::PopToDepth { depth: 0 },
        ),
        input(
            "pop to depth beyond modal depth is invalid",
            NavigationEvent::PopToDepth { depth: 2 },
        ),
        input(
            "pop to depth 1 in modal",
            NavigationEvent::PopToDepth { depth: 1 },
        ),
        input("back dismisses modal", NavigationEvent::Back),
        input(
            "present modal again",
            present_modal("/modal-root", ModalPresentation::Sheet)?,
        ),
        input(
            "present nested modal",
            present_modal("/nested", ModalPresentation::FullScreen)?,
        ),
        input("push inside nested modal", push("/nested-detail")?),
        input("dismiss nested modal", NavigationEvent::DismissModal),
        input("dismiss all modals", NavigationEvent::DismissAllModals),
        input(
            "present modal before switching tab",
            present_modal("/modal-root", ModalPresentation::Sheet)?,
        ),
        input("switch to feed clears modals", switch_tab("feed")?),
        input("switch to unknown tab is invalid", switch_tab("missing")?),
        input("push detail on feed", push("/feed-detail")?),
        input("reset active tab", reset("/reset")?),
        input(
            "dismiss modal with no modal is invalid",
            NavigationEvent::DismissModal,
        ),
        input("back at root is invalid", NavigationEvent::Back),
    ];
    Ok(record_golden_sequence(
        RouterReducer::<SerializedRoute>::new(),
        "navigation sequence",
        None,
        initial.clone(),
        initial,
        inputs,
        next_navigation,
    ))
}

#[test]
fn replay_navigation_sequence_fixture_succeeds_when_checked_in()
-> Result<(), Box<dyn std::error::Error>> {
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
        NavigationState<SerializedRoute>,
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
    Ok(())
}
