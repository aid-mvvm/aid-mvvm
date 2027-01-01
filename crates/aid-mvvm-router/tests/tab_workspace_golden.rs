#![cfg(not(target_arch = "wasm32"))]

use std::path::PathBuf;

use aid_mvvm_core::EffectId;
use aid_mvvm_core::testing::{
    GoldenInput, GoldenReplayError, GoldenSequence, parse_golden_sequence, record_golden_sequence,
    replay_golden_sequence, update_golden_file, verify_golden_file,
};
use aid_mvvm_router::error::RouterError;
use aid_mvvm_router::event::NavigationEvent;
use aid_mvvm_router::route::SerializedRoute;
use aid_mvvm_router::state::{NavigationStack, NavigationState, TabId};
use aid_mvvm_router::tabs::{
    DeepLinkTabPolicy, DocumentTab, TabPlacement, TabWorkspace, TabWorkspaceEffect,
    TabWorkspaceEvent, TabWorkspaceReducer,
};

type TabWorkspaceGoldenSequence = GoldenSequence<
    TabWorkspace<SerializedRoute>,
    TabWorkspaceEvent<SerializedRoute>,
    TabWorkspaceEffect,
    String,
    RouterError,
>;

fn next_tab_workspace(
    _current: &String,
    state: &TabWorkspace<SerializedRoute>,
    _effects: &[TabWorkspaceEffect],
) -> String {
    match state.active() {
        Some(tab) => match tab.navigation.active_route() {
            Ok(route) => format!("{}:{}", tab.id.as_str(), route.path),
            Err(_) => format!("{}:<invalid navigation>", tab.id.as_str()),
        },
        None => "<no active tab>".to_owned(),
    }
}

fn fixture_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("fixtures/golden/tab_workspace_sequence.json")
}

fn deep_link_stack_fixture_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("fixtures/golden/tab_workspace_deep_link_stack_sequence.json")
}

fn tab_id(value: &str) -> Result<TabId, Box<dyn std::error::Error>> {
    Ok(TabId::new(value)?)
}

fn effect_id(value: &str) -> Result<EffectId, Box<dyn std::error::Error>> {
    Ok(EffectId::new(value)?)
}

fn route(path: &str) -> Result<SerializedRoute, Box<dyn std::error::Error>> {
    Ok(SerializedRoute::from_path(path)?)
}

fn input(
    label: &str,
    event: TabWorkspaceEvent<SerializedRoute>,
) -> (
    Option<String>,
    GoldenInput<TabWorkspaceEvent<SerializedRoute>>,
) {
    (Some(label.to_string()), GoldenInput::Event { event })
}

fn open(
    id: &str,
    title: &str,
    root: &str,
    placement: TabPlacement,
) -> Result<TabWorkspaceEvent<SerializedRoute>, Box<dyn std::error::Error>> {
    Ok(TabWorkspaceEvent::Open {
        tab_id: tab_id(id)?,
        title: title.to_owned(),
        root: route(root)?,
        placement,
    })
}

fn select(id: &str) -> Result<TabWorkspaceEvent<SerializedRoute>, Box<dyn std::error::Error>> {
    Ok(TabWorkspaceEvent::Select {
        tab_id: tab_id(id)?,
    })
}

fn close(id: &str) -> Result<TabWorkspaceEvent<SerializedRoute>, Box<dyn std::error::Error>> {
    Ok(TabWorkspaceEvent::Close {
        tab_id: tab_id(id)?,
    })
}

fn push(path: &str) -> Result<TabWorkspaceEvent<SerializedRoute>, Box<dyn std::error::Error>> {
    Ok(TabWorkspaceEvent::Navigate {
        event: NavigationEvent::Push {
            route: route(path)?,
        },
    })
}

fn track_effect(
    id: &str,
    effect: &str,
) -> Result<TabWorkspaceEvent<SerializedRoute>, Box<dyn std::error::Error>> {
    Ok(TabWorkspaceEvent::TrackEffect {
        tab_id: tab_id(id)?,
        effect_id: effect_id(effect)?,
    })
}

fn open_deep_link(
    id: &str,
    title: &str,
    path: &str,
    policy: DeepLinkTabPolicy,
    placement: TabPlacement,
) -> Result<TabWorkspaceEvent<SerializedRoute>, Box<dyn std::error::Error>> {
    Ok(TabWorkspaceEvent::OpenDeepLink {
        tab_id: tab_id(id)?,
        title: title.to_owned(),
        route: route(path)?,
        policy,
        placement,
    })
}

fn restored_workspace() -> Result<TabWorkspace<SerializedRoute>, Box<dyn std::error::Error>> {
    let mut workspace =
        TabWorkspace::with_pinned_home(tab_id("home")?, "Home".to_owned(), route("/home")?);
    workspace.tabs.push(DocumentTab::new(
        tab_id("restored")?,
        "Restored".to_owned(),
        NavigationState::with_root(route("/restored")?),
    ));
    workspace.active_tab = Some(tab_id("restored")?);
    Ok(workspace)
}

fn open_deep_link_stack(
    id: &str,
    title: &str,
    paths: &[&str],
    policy: DeepLinkTabPolicy,
    placement: TabPlacement,
) -> Result<TabWorkspaceEvent<SerializedRoute>, Box<dyn std::error::Error>> {
    let mut routes = Vec::new();
    for path in paths {
        routes.push(route(path)?);
    }
    Ok(TabWorkspaceEvent::OpenDeepLinkStack {
        tab_id: tab_id(id)?,
        title: title.to_owned(),
        routes,
        policy,
        placement,
    })
}

fn back() -> Result<TabWorkspaceEvent<SerializedRoute>, Box<dyn std::error::Error>> {
    Ok(TabWorkspaceEvent::Navigate {
        event: NavigationEvent::Back,
    })
}

fn restored_deep_link_stack_workspace()
-> Result<TabWorkspace<SerializedRoute>, Box<dyn std::error::Error>> {
    let mut workspace =
        TabWorkspace::with_pinned_home(tab_id("home")?, "Home".to_owned(), route("/home")?);
    let stack = NavigationStack::from_routes(vec![
        route("/home")?,
        route("/section")?,
        route("/detail")?,
        route("/destination")?,
    ])?;
    let navigation = NavigationState::with_stack(stack)?;
    workspace.tabs.push(DocumentTab::new(
        tab_id("linked")?,
        "Linked".to_owned(),
        navigation,
    ));
    workspace.active_tab = Some(tab_id("linked")?);
    Ok(workspace)
}

fn build_tab_workspace_deep_link_stack_sequence()
-> Result<TabWorkspaceGoldenSequence, Box<dyn std::error::Error>> {
    let initial =
        TabWorkspace::with_pinned_home(tab_id("home")?, "Home".to_owned(), route("/home")?);
    let initial_navigation = next_tab_workspace(&String::new(), &initial, &[]);
    let inputs = vec![
        input(
            "open a new document tab with a full deep link stack",
            open_deep_link_stack(
                "linked",
                "Linked",
                &["/home", "/section", "/detail", "/destination"],
                DeepLinkTabPolicy::OpenNew,
                TabPlacement::End,
            )?,
        ),
        input("back inside the deep link stack tab", back()?),
        input(
            "open another document tab at the end",
            open("extra", "Extra", "/extra", TabPlacement::End)?,
        ),
        input(
            "focus existing deep link stack tab preserving its stack",
            open_deep_link_stack(
                "linked",
                "Linked",
                &["/ignored", "/ignored/detail"],
                DeepLinkTabPolicy::FocusExisting,
                TabPlacement::End,
            )?,
        ),
        input(
            "restore the workspace preserving the deep link stack",
            TabWorkspaceEvent::Restore {
                workspace: restored_deep_link_stack_workspace()?,
            },
        ),
    ];
    Ok(record_golden_sequence(
        TabWorkspaceReducer::<SerializedRoute>::new(),
        "tab workspace deep link stack sequence",
        None,
        initial.clone(),
        initial_navigation,
        inputs,
        next_tab_workspace,
    ))
}

fn build_tab_workspace_sequence() -> Result<TabWorkspaceGoldenSequence, Box<dyn std::error::Error>>
{
    let initial =
        TabWorkspace::with_pinned_home(tab_id("home")?, "Home".to_owned(), route("/home")?);
    let initial_navigation = next_tab_workspace(&String::new(), &initial, &[]);
    let inputs = vec![
        input(
            "open a document tab at the end",
            open("first", "First", "/first", TabPlacement::End)?,
        ),
        input(
            "open another document tab at the end",
            open("second", "Second", "/second", TabPlacement::End)?,
        ),
        input("select a tab", select("first")?),
        input(
            "open a document tab after the active tab",
            open(
                "inserted",
                "Inserted",
                "/inserted",
                TabPlacement::AfterActive,
            )?,
        ),
        input(
            "reorder a tab",
            TabWorkspaceEvent::Reorder {
                tab_id: tab_id("second")?,
                to_index: 1,
            },
        ),
        input(
            "navigate by pushing a route on the active tab",
            push("/inserted/detail")?,
        ),
        input(
            "track an outstanding effect on a document tab",
            track_effect("inserted", "inserted-effect")?,
        ),
        input("close an inactive tab", close("first")?),
        input(
            "close the active tab and cancel its outstanding effect",
            close("inserted")?,
        ),
        input(
            "open a document tab at the end again",
            open("last", "Last", "/last", TabPlacement::End)?,
        ),
        input("close an inactive tab again", close("second")?),
        input(
            "close the last document tab leaving the pinned home active",
            close("last")?,
        ),
        input(
            "open a shared document tab at the end",
            open("shared", "Shared", "/shared", TabPlacement::End)?,
        ),
        input(
            "deep link with FocusExisting focuses an existing tab",
            open_deep_link(
                "linked-focus",
                "Linked Focus",
                "/shared",
                DeepLinkTabPolicy::FocusExisting,
                TabPlacement::End,
            )?,
        ),
        input(
            "deep link with OpenNew opens a new tab",
            open_deep_link(
                "linked-new",
                "Linked New",
                "/shared",
                DeepLinkTabPolicy::OpenNew,
                TabPlacement::End,
            )?,
        ),
        input(
            "track an outstanding effect on the deep linked tab",
            track_effect("linked-new", "linked-effect")?,
        ),
        input(
            "open an extra document tab at the end",
            open("extra", "Extra", "/extra", TabPlacement::End)?,
        ),
        input(
            "close others and cancel closed tab effects",
            TabWorkspaceEvent::CloseOthers {
                tab_id: tab_id("shared")?,
            },
        ),
        input("select next wraps around", TabWorkspaceEvent::SelectNext),
        input(
            "select previous wraps around",
            TabWorkspaceEvent::SelectPrevious,
        ),
        input(
            "restore the workspace from a serialized workspace",
            TabWorkspaceEvent::Restore {
                workspace: restored_workspace()?,
            },
        ),
    ];
    Ok(record_golden_sequence(
        TabWorkspaceReducer::<SerializedRoute>::new(),
        "tab workspace sequence",
        None,
        initial.clone(),
        initial_navigation,
        inputs,
        next_tab_workspace,
    ))
}

#[test]
fn replay_tab_workspace_deep_link_stack_sequence_fixture_succeeds()
-> Result<(), Box<dyn std::error::Error>> {
    verify_golden_file(
        TabWorkspaceReducer::<SerializedRoute>::new(),
        deep_link_stack_fixture_path(),
        next_tab_workspace,
    )?;
    Ok(())
}

#[test]
fn replay_tab_workspace_sequence_fixture_succeeds() -> Result<(), Box<dyn std::error::Error>> {
    verify_golden_file(
        TabWorkspaceReducer::<SerializedRoute>::new(),
        fixture_path(),
        next_tab_workspace,
    )?;
    Ok(())
}

#[test]
fn replay_detects_tampered_tab_workspace_expected_state() -> Result<(), Box<dyn std::error::Error>>
{
    let contents = std::fs::read_to_string(fixture_path())?;
    let mut sequence = parse_golden_sequence::<
        TabWorkspace<SerializedRoute>,
        TabWorkspaceEvent<SerializedRoute>,
        TabWorkspaceEffect,
        String,
        RouterError,
    >(&contents)?;
    if sequence.steps.is_empty() {
        return Err("expected at least one golden step".into());
    }
    sequence.steps[0].expected.state =
        TabWorkspace::with_pinned_home(tab_id("home")?, "Home".to_owned(), route("/feed")?);
    match replay_golden_sequence(
        TabWorkspaceReducer::<SerializedRoute>::new(),
        &sequence,
        next_tab_workspace,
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
    update_golden_file(fixture_path(), &build_tab_workspace_sequence()?)?;
    update_golden_file(
        deep_link_stack_fixture_path(),
        &build_tab_workspace_deep_link_stack_sequence()?,
    )?;
    Ok(())
}
