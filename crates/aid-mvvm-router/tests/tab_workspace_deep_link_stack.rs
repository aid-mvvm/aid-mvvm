// Tests for TabWorkspace document tabs opened from reconstructed deep-link stacks.

#![cfg(not(target_arch = "wasm32"))]

use aid_mvvm_core::EffectId;
use aid_mvvm_router::event::NavigationEvent;
use aid_mvvm_router::route::SerializedRoute;
use aid_mvvm_router::state::{ModalPresentation, NavigationRoot, TabId};
use aid_mvvm_router::tab_transitions::{
    SerializedTabWorkspaceCommand, TabWorkspaceCommand, TabWorkspaceReduction,
    reduce_serialized_tab_workspace_command, reduce_tab_workspace_command,
};
use aid_mvvm_router::tabs::{
    DeepLinkTabPolicy, SerializedNavigationRoot, SerializedTabWorkspace,
    SerializedTabWorkspaceEvent, TabPlacement, TabWorkspace, TabWorkspaceEffect, TabWorkspaceEvent,
};
use aid_mvvm_router::transition::{
    NavigationTransition, NavigationTransitionDefaults, NavigationTransitionKind,
    ResolvedNavigationTransition, TransitionDirection,
};

fn tab_id(value: &str) -> Result<TabId, Box<dyn std::error::Error>> {
    Ok(TabId::new(value)?)
}

fn route(path: &str) -> Result<SerializedRoute, Box<dyn std::error::Error>> {
    Ok(SerializedRoute::from_path(path)?)
}

fn effect_id(value: &str) -> Result<EffectId, Box<dyn std::error::Error>> {
    Ok(EffectId::new(value)?)
}

fn initial_workspace() -> Result<TabWorkspace<SerializedRoute>, Box<dyn std::error::Error>> {
    Ok(TabWorkspace::with_pinned_home(
        tab_id("home")?,
        "Home".to_owned(),
        route("/home")?,
    ))
}

fn assert_transition(
    transition: &Option<ResolvedNavigationTransition>,
    expected: NavigationTransition,
) -> Result<(), Box<dyn std::error::Error>> {
    match transition {
        Some(resolved) if resolved.transition == expected => Ok(()),
        _ => Err("expected transition".into()),
    }
}

fn assert_back_transition(
    transition: &Option<ResolvedNavigationTransition>,
) -> Result<(), Box<dyn std::error::Error>> {
    match transition {
        Some(resolved)
            if resolved.transition == NavigationTransition::PlatformDefault
                && resolved.kind == NavigationTransitionKind::Pop
                && resolved.direction == TransitionDirection::Reverse =>
        {
            Ok(())
        }
        _ => Err("expected back transition".into()),
    }
}

fn stack_paths(
    state: &TabWorkspace<SerializedRoute>,
    id: &TabId,
) -> Result<Vec<String>, Box<dyn std::error::Error>> {
    match state.tab(id) {
        Some(tab) => match &tab.navigation.root {
            NavigationRoot::Stack { stack } => Ok(stack
                .routes
                .iter()
                .map(|route| route.path.clone())
                .collect()),
            NavigationRoot::Tabs { .. } => Err("expected a stack root".into()),
        },
        None => Err("missing tab".into()),
    }
}

fn active_tab_id(
    state: &TabWorkspace<SerializedRoute>,
) -> Result<TabId, Box<dyn std::error::Error>> {
    match state.active_tab() {
        Some(id) => Ok(id.clone()),
        None => Err("missing active tab".into()),
    }
}

fn open_deep_link_stack(
    state: &TabWorkspace<SerializedRoute>,
    next_sequence_id: &mut u64,
    tab_id: TabId,
    title: String,
    routes: Vec<SerializedRoute>,
    policy: DeepLinkTabPolicy,
    placement: TabPlacement,
) -> Result<TabWorkspaceReduction<SerializedRoute>, Box<dyn std::error::Error>> {
    let command = TabWorkspaceCommand::new(TabWorkspaceEvent::OpenDeepLinkStack {
        tab_id,
        title,
        routes,
        policy,
        placement,
    });
    Ok(reduce_tab_workspace_command(
        state,
        command,
        &NavigationTransitionDefaults::default(),
        next_sequence_id,
    )?)
}

fn navigate(
    state: &TabWorkspace<SerializedRoute>,
    next_sequence_id: &mut u64,
    event: NavigationEvent<SerializedRoute>,
) -> Result<TabWorkspaceReduction<SerializedRoute>, Box<dyn std::error::Error>> {
    let command = TabWorkspaceCommand::new(TabWorkspaceEvent::Navigate { event });
    Ok(reduce_tab_workspace_command(
        state,
        command,
        &NavigationTransitionDefaults::default(),
        next_sequence_id,
    )?)
}

fn full_stack() -> Result<Vec<SerializedRoute>, Box<dyn std::error::Error>> {
    Ok(vec![
        route("/home")?,
        route("/section")?,
        route("/detail")?,
        route("/destination")?,
    ])
}

#[test]
fn open_deep_link_stack_creates_tab_with_full_stack_and_none_transition()
-> Result<(), Box<dyn std::error::Error>> {
    let mut next_sequence_id = 0u64;
    let initial = initial_workspace()?;
    let reduction = open_deep_link_stack(
        &initial,
        &mut next_sequence_id,
        tab_id("linked")?,
        "Linked".to_owned(),
        full_stack()?,
        DeepLinkTabPolicy::OpenNew,
        TabPlacement::End,
    )?;
    assert_transition(&reduction.transition, NavigationTransition::None)?;
    assert_eq!(
        stack_paths(&reduction.state, &tab_id("linked")?)?,
        vec![
            "/home".to_owned(),
            "/section".to_owned(),
            "/detail".to_owned(),
            "/destination".to_owned()
        ]
    );
    assert_eq!(active_tab_id(&reduction.state)?, tab_id("linked")?);
    Ok(())
}

#[test]
fn back_inside_deep_link_stack_tab_pops_one_level() -> Result<(), Box<dyn std::error::Error>> {
    let mut next_sequence_id = 0u64;
    let initial = initial_workspace()?;
    let opened = open_deep_link_stack(
        &initial,
        &mut next_sequence_id,
        tab_id("linked")?,
        "Linked".to_owned(),
        full_stack()?,
        DeepLinkTabPolicy::OpenNew,
        TabPlacement::End,
    )?;
    let reduction = navigate(&opened.state, &mut next_sequence_id, NavigationEvent::Back)?;
    assert_back_transition(&reduction.transition)?;
    assert_eq!(
        stack_paths(&reduction.state, &tab_id("linked")?)?,
        vec![
            "/home".to_owned(),
            "/section".to_owned(),
            "/detail".to_owned()
        ]
    );
    Ok(())
}

#[test]
fn focus_existing_preserves_stack_and_modals() -> Result<(), Box<dyn std::error::Error>> {
    let mut next_sequence_id = 0u64;
    let initial = initial_workspace()?;
    let opened = open_deep_link_stack(
        &initial,
        &mut next_sequence_id,
        tab_id("linked")?,
        "Linked".to_owned(),
        full_stack()?,
        DeepLinkTabPolicy::OpenNew,
        TabPlacement::End,
    )?;
    let with_modal = navigate(
        &opened.state,
        &mut next_sequence_id,
        NavigationEvent::PresentModal {
            route: route("/linked-modal")?,
            presentation: ModalPresentation::Sheet,
        },
    )?;
    let extra_command = TabWorkspaceCommand::new(TabWorkspaceEvent::Open {
        tab_id: tab_id("extra")?,
        title: "Extra".to_owned(),
        root: route("/extra")?,
        placement: TabPlacement::End,
    });
    let with_extra = reduce_tab_workspace_command(
        &with_modal.state,
        extra_command,
        &NavigationTransitionDefaults::default(),
        &mut next_sequence_id,
    )?;
    let reduction = open_deep_link_stack(
        &with_extra.state,
        &mut next_sequence_id,
        tab_id("linked")?,
        "Linked".to_owned(),
        vec![route("/ignored")?, route("/ignored/detail")?],
        DeepLinkTabPolicy::FocusExisting,
        TabPlacement::End,
    )?;
    assert_transition(&reduction.transition, NavigationTransition::None)?;
    assert_eq!(active_tab_id(&reduction.state)?, tab_id("linked")?);
    assert_eq!(
        stack_paths(&reduction.state, &tab_id("linked")?)?,
        vec![
            "/home".to_owned(),
            "/section".to_owned(),
            "/detail".to_owned(),
            "/destination".to_owned()
        ]
    );
    let tab = match reduction.state.tab(&tab_id("linked")?) {
        Some(tab) => tab,
        None => return Err("missing linked tab".into()),
    };
    assert_eq!(tab.navigation.modals.len(), 1);
    let modal = match tab.navigation.modals.first() {
        Some(modal) => modal,
        None => return Err("missing modal".into()),
    };
    let modal_route = match modal.stack.routes.first() {
        Some(route) => route,
        None => return Err("missing modal route".into()),
    };
    assert_eq!(modal_route.path, "/linked-modal");
    Ok(())
}

#[test]
fn restore_preserves_deep_link_stack_and_resolves_to_none() -> Result<(), Box<dyn std::error::Error>>
{
    let mut next_sequence_id = 0u64;
    let initial = initial_workspace()?;
    let opened = open_deep_link_stack(
        &initial,
        &mut next_sequence_id,
        tab_id("linked")?,
        "Linked".to_owned(),
        full_stack()?,
        DeepLinkTabPolicy::OpenNew,
        TabPlacement::End,
    )?;
    let json = opened.state.to_json()?;
    let restored = TabWorkspace::from_json(&json)?;
    let fresh = initial_workspace()?;
    let command = TabWorkspaceCommand::new(TabWorkspaceEvent::Restore {
        workspace: restored,
    });
    let reduction = reduce_tab_workspace_command(
        &fresh,
        command,
        &NavigationTransitionDefaults::default(),
        &mut next_sequence_id,
    )?;
    assert_transition(&reduction.transition, NavigationTransition::None)?;
    assert_eq!(
        stack_paths(&reduction.state, &tab_id("linked")?)?,
        vec![
            "/home".to_owned(),
            "/section".to_owned(),
            "/detail".to_owned(),
            "/destination".to_owned()
        ]
    );
    Ok(())
}

#[test]
fn serialized_open_deep_link_stack_round_trips_through_json()
-> Result<(), Box<dyn std::error::Error>> {
    let mut next_sequence_id = 0u64;
    let initial: SerializedTabWorkspace = initial_workspace()?.into();
    let event = SerializedTabWorkspaceEvent::OpenDeepLinkStack {
        tab_id: tab_id("linked")?,
        title: "Linked".to_owned(),
        routes: full_stack()?,
        policy: DeepLinkTabPolicy::OpenNew,
        placement: TabPlacement::End,
    };
    let json = serde_json::to_string(&event)?;
    let parsed: SerializedTabWorkspaceEvent = serde_json::from_str(&json)?;
    assert_eq!(parsed, event);
    let command = SerializedTabWorkspaceCommand {
        event: parsed,
        transition: None,
    };
    let outcome = reduce_serialized_tab_workspace_command(
        initial,
        command,
        &NavigationTransitionDefaults::default(),
        &mut next_sequence_id,
    )?;
    assert_transition(&outcome.transition, NavigationTransition::None)?;
    let linked_id = tab_id("linked")?;
    let tab = match outcome.state.tabs.iter().find(|tab| tab.id == linked_id) {
        Some(tab) => tab,
        None => return Err("missing linked tab".into()),
    };
    let paths = match &tab.navigation.root {
        SerializedNavigationRoot::Stack { stack } => stack
            .routes
            .iter()
            .map(|route| route.path.clone())
            .collect::<Vec<_>>(),
        SerializedNavigationRoot::Tabs { .. } => return Err("expected a stack root".into()),
    };
    assert_eq!(
        paths,
        vec![
            "/home".to_owned(),
            "/section".to_owned(),
            "/detail".to_owned(),
            "/destination".to_owned()
        ]
    );
    Ok(())
}

#[test]
fn replace_active_replaces_navigation_and_cancels_outstanding_effects()
-> Result<(), Box<dyn std::error::Error>> {
    let mut next_sequence_id = 0u64;
    let initial = initial_workspace()?;
    let open_command = TabWorkspaceCommand::new(TabWorkspaceEvent::Open {
        tab_id: tab_id("doc")?,
        title: "Doc".to_owned(),
        root: route("/doc")?,
        placement: TabPlacement::End,
    });
    let opened = reduce_tab_workspace_command(
        &initial,
        open_command,
        &NavigationTransitionDefaults::default(),
        &mut next_sequence_id,
    )?;
    let track_command = TabWorkspaceCommand::new(TabWorkspaceEvent::TrackEffect {
        tab_id: tab_id("doc")?,
        effect_id: effect_id("doc-effect")?,
    });
    let tracked = reduce_tab_workspace_command(
        &opened.state,
        track_command,
        &NavigationTransitionDefaults::default(),
        &mut next_sequence_id,
    )?;
    let with_modal = navigate(
        &tracked.state,
        &mut next_sequence_id,
        NavigationEvent::PresentModal {
            route: route("/doc-modal")?,
            presentation: ModalPresentation::Sheet,
        },
    )?;
    let reduction = open_deep_link_stack(
        &with_modal.state,
        &mut next_sequence_id,
        tab_id("replaced")?,
        "Replaced".to_owned(),
        full_stack()?,
        DeepLinkTabPolicy::ReplaceActive,
        TabPlacement::End,
    )?;
    assert_eq!(active_tab_id(&reduction.state)?, tab_id("doc")?);
    assert_eq!(
        stack_paths(&reduction.state, &tab_id("doc")?)?,
        vec![
            "/home".to_owned(),
            "/section".to_owned(),
            "/detail".to_owned(),
            "/destination".to_owned()
        ]
    );
    let tab = match reduction.state.tab(&tab_id("doc")?) {
        Some(tab) => tab,
        None => return Err("missing doc tab".into()),
    };
    assert_eq!(tab.title, "Replaced");
    assert_eq!(tab.navigation.modals.len(), 0);
    assert_eq!(tab.outstanding_effects.len(), 0);
    let effect = match reduction.effects.first() {
        Some(effect) => effect,
        None => return Err("missing cancel effect".into()),
    };
    match effect {
        TabWorkspaceEffect::Cancel { effect_id } => {
            assert_eq!(effect_id.as_str(), "doc-effect");
        }
    }
    Ok(())
}
