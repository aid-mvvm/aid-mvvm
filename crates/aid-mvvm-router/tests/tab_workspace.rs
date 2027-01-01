use aid_mvvm_core::EffectId;
use aid_mvvm_router::error::RouterError;
use aid_mvvm_router::event::NavigationEvent;
use aid_mvvm_router::route::SerializedRoute;
use aid_mvvm_router::state::TabId;
use aid_mvvm_router::tabs::{
    DeepLinkTabPolicy, TabPlacement, TabWorkspace, TabWorkspaceEffect, TabWorkspaceEvent,
    reduce_tab_workspace,
};

fn tab_id(value: &str) -> Result<TabId, RouterError> {
    TabId::new(value)
}

fn effect_id(value: &str) -> Result<EffectId, Box<dyn std::error::Error>> {
    Ok(EffectId::new(value)?)
}

fn route(path: &str) -> Result<SerializedRoute, RouterError> {
    SerializedRoute::from_path(path)
}

fn reduce_ok(
    workspace: &TabWorkspace<SerializedRoute>,
    event: TabWorkspaceEvent<SerializedRoute>,
) -> Result<(TabWorkspace<SerializedRoute>, Vec<TabWorkspaceEffect>), RouterError> {
    reduce_tab_workspace(workspace, event)
}

fn open(
    workspace: &TabWorkspace<SerializedRoute>,
    id: &str,
    title: &str,
    root: &str,
    placement: TabPlacement,
) -> Result<TabWorkspace<SerializedRoute>, RouterError> {
    reduce_ok(
        workspace,
        TabWorkspaceEvent::Open {
            tab_id: tab_id(id)?,
            title: title.to_owned(),
            root: route(root)?,
            placement,
        },
    )
    .map(|(workspace, _)| workspace)
}

fn home_workspace() -> Result<TabWorkspace<SerializedRoute>, RouterError> {
    Ok(TabWorkspace::with_pinned_home(
        tab_id("home")?,
        "Home".to_owned(),
        route("/home")?,
    ))
}

fn tab_ids(workspace: &TabWorkspace<SerializedRoute>) -> Result<Vec<String>, RouterError> {
    Ok(workspace
        .tabs()
        .iter()
        .map(|tab| tab.id.as_str().to_owned())
        .collect())
}

fn active_id(workspace: &TabWorkspace<SerializedRoute>) -> Result<Option<String>, RouterError> {
    Ok(workspace.active_tab().map(|id| id.as_str().to_owned()))
}

fn active_route(
    workspace: &TabWorkspace<SerializedRoute>,
    id: &str,
) -> Result<SerializedRoute, RouterError> {
    let tab = workspace
        .tab(&tab_id(id)?)
        .ok_or_else(|| RouterError::UnknownTab {
            tab_id: id.to_owned(),
        })?;
    Ok(tab.navigation.active_route()?.clone())
}

#[test]
fn open_at_end_and_after_active_makes_new_tab_active() -> Result<(), Box<dyn std::error::Error>> {
    let workspace = home_workspace()?;
    let workspace = open(&workspace, "first", "First", "/first", TabPlacement::End)?;
    assert_eq!(tab_ids(&workspace)?, vec!["home", "first"]);
    assert_eq!(active_id(&workspace)?, Some("first".to_owned()));

    let workspace = open(&workspace, "second", "Second", "/second", TabPlacement::End)?;
    assert_eq!(tab_ids(&workspace)?, vec!["home", "first", "second"]);
    assert_eq!(active_id(&workspace)?, Some("second".to_owned()));

    // Active tab is "second" (last), so AfterActive appends at the end.
    let workspace = open(
        &workspace,
        "third",
        "Third",
        "/third",
        TabPlacement::AfterActive,
    )?;
    assert_eq!(
        tab_ids(&workspace)?,
        vec!["home", "first", "second", "third"]
    );
    assert_eq!(active_id(&workspace)?, Some("third".to_owned()));

    // Select "first", then AfterActive inserts directly after it.
    let workspace = reduce_ok(
        &workspace,
        TabWorkspaceEvent::Select {
            tab_id: tab_id("first")?,
        },
    )?
    .0;
    let workspace = open(
        &workspace,
        "inserted",
        "Inserted",
        "/inserted",
        TabPlacement::AfterActive,
    )?;
    assert_eq!(
        tab_ids(&workspace)?,
        vec!["home", "first", "inserted", "second", "third"]
    );
    assert_eq!(active_id(&workspace)?, Some("inserted".to_owned()));
    Ok(())
}

#[test]
fn selecting_a_tab_changes_the_active_tab() -> Result<(), Box<dyn std::error::Error>> {
    let workspace = home_workspace()?;
    let workspace = open(&workspace, "one", "One", "/one", TabPlacement::End)?;
    let workspace = open(&workspace, "two", "Two", "/two", TabPlacement::End)?;

    let (workspace, effects) = reduce_ok(
        &workspace,
        TabWorkspaceEvent::Select {
            tab_id: tab_id("one")?,
        },
    )?;
    assert_eq!(active_id(&workspace)?, Some("one".to_owned()));
    assert!(effects.is_empty());
    Ok(())
}

#[test]
fn closing_an_inactive_tab_keeps_the_active_tab() -> Result<(), Box<dyn std::error::Error>> {
    let workspace = home_workspace()?;
    let workspace = open(&workspace, "one", "One", "/one", TabPlacement::End)?;
    let workspace = open(&workspace, "two", "Two", "/two", TabPlacement::End)?;
    let workspace = reduce_ok(
        &workspace,
        TabWorkspaceEvent::Select {
            tab_id: tab_id("one")?,
        },
    )?
    .0;

    let (workspace, effects) = reduce_ok(
        &workspace,
        TabWorkspaceEvent::Close {
            tab_id: tab_id("two")?,
        },
    )?;
    assert_eq!(tab_ids(&workspace)?, vec!["home", "one"]);
    assert_eq!(active_id(&workspace)?, Some("one".to_owned()));
    assert!(effects.is_empty());
    Ok(())
}

#[test]
fn closing_the_active_tab_selects_the_tab_moving_into_its_index()
-> Result<(), Box<dyn std::error::Error>> {
    let workspace = home_workspace()?;
    let workspace = open(&workspace, "one", "One", "/one", TabPlacement::End)?;
    let workspace = open(&workspace, "two", "Two", "/two", TabPlacement::End)?;
    let workspace = reduce_ok(
        &workspace,
        TabWorkspaceEvent::Select {
            tab_id: tab_id("one")?,
        },
    )?
    .0;

    let (workspace, _) = reduce_ok(
        &workspace,
        TabWorkspaceEvent::Close {
            tab_id: tab_id("one")?,
        },
    )?;
    assert_eq!(tab_ids(&workspace)?, vec!["home", "two"]);
    assert_eq!(active_id(&workspace)?, Some("two".to_owned()));
    Ok(())
}

#[test]
fn closing_the_active_last_tab_selects_the_previous_tab() -> Result<(), Box<dyn std::error::Error>>
{
    let workspace = home_workspace()?;
    let workspace = open(&workspace, "one", "One", "/one", TabPlacement::End)?;
    let workspace = open(&workspace, "two", "Two", "/two", TabPlacement::End)?;

    let (workspace, _) = reduce_ok(
        &workspace,
        TabWorkspaceEvent::Close {
            tab_id: tab_id("two")?,
        },
    )?;
    assert_eq!(tab_ids(&workspace)?, vec!["home", "one"]);
    assert_eq!(active_id(&workspace)?, Some("one".to_owned()));
    Ok(())
}

#[test]
fn closing_the_last_document_tab_leaves_the_pinned_home_active()
-> Result<(), Box<dyn std::error::Error>> {
    let workspace = home_workspace()?;
    let workspace = open(&workspace, "only", "Only", "/only", TabPlacement::End)?;

    let (workspace, _) = reduce_ok(
        &workspace,
        TabWorkspaceEvent::Close {
            tab_id: tab_id("only")?,
        },
    )?;
    assert_eq!(tab_ids(&workspace)?, vec!["home"]);
    assert_eq!(active_id(&workspace)?, Some("home".to_owned()));
    Ok(())
}

#[test]
fn closing_the_last_tab_without_a_home_leaves_no_active_tab()
-> Result<(), Box<dyn std::error::Error>> {
    let workspace = TabWorkspace::empty();
    let workspace = open(&workspace, "only", "Only", "/only", TabPlacement::End)?;

    let (workspace, _) = reduce_ok(
        &workspace,
        TabWorkspaceEvent::Close {
            tab_id: tab_id("only")?,
        },
    )?;
    assert!(workspace.tabs().is_empty());
    assert_eq!(active_id(&workspace)?, None);
    Ok(())
}

#[test]
fn closing_the_pinned_home_tab_fails() -> Result<(), Box<dyn std::error::Error>> {
    let workspace = home_workspace()?;
    let result = reduce_tab_workspace(
        &workspace,
        TabWorkspaceEvent::Close {
            tab_id: tab_id("home")?,
        },
    );
    assert_eq!(result, Err(RouterError::CannotClosePinnedTab));
    Ok(())
}

#[test]
fn close_others_keeps_chosen_and_pinned_and_cancels_closed_effects()
-> Result<(), Box<dyn std::error::Error>> {
    let workspace = home_workspace()?;
    let workspace = open(&workspace, "keep", "Keep", "/keep", TabPlacement::End)?;
    let workspace = open(
        &workspace,
        "drop-one",
        "Drop One",
        "/drop-one",
        TabPlacement::End,
    )?;
    let workspace = open(
        &workspace,
        "drop-two",
        "Drop Two",
        "/drop-two",
        TabPlacement::End,
    )?;

    let workspace = reduce_ok(
        &workspace,
        TabWorkspaceEvent::TrackEffect {
            tab_id: tab_id("drop-one")?,
            effect_id: effect_id("effect-one")?,
        },
    )?
    .0;
    let workspace = reduce_ok(
        &workspace,
        TabWorkspaceEvent::TrackEffect {
            tab_id: tab_id("drop-two")?,
            effect_id: effect_id("effect-two")?,
        },
    )?
    .0;

    let (workspace, effects) = reduce_ok(
        &workspace,
        TabWorkspaceEvent::CloseOthers {
            tab_id: tab_id("keep")?,
        },
    )?;
    assert_eq!(tab_ids(&workspace)?, vec!["home", "keep"]);
    assert_eq!(active_id(&workspace)?, Some("keep".to_owned()));
    assert_eq!(
        effects,
        vec![
            TabWorkspaceEffect::Cancel {
                effect_id: effect_id("effect-one")?,
            },
            TabWorkspaceEffect::Cancel {
                effect_id: effect_id("effect-two")?,
            },
        ]
    );
    Ok(())
}

#[test]
fn reorder_moves_a_tab_and_rejects_invalid_moves() -> Result<(), Box<dyn std::error::Error>> {
    let workspace = home_workspace()?;
    let workspace = open(&workspace, "one", "One", "/one", TabPlacement::End)?;
    let workspace = open(&workspace, "two", "Two", "/two", TabPlacement::End)?;
    let workspace = open(&workspace, "three", "Three", "/three", TabPlacement::End)?;

    let (workspace, _) = reduce_ok(
        &workspace,
        TabWorkspaceEvent::Reorder {
            tab_id: tab_id("three")?,
            to_index: 1,
        },
    )?;
    assert_eq!(tab_ids(&workspace)?, vec!["home", "three", "one", "two"]);

    let pinned_result = reduce_tab_workspace(
        &workspace,
        TabWorkspaceEvent::Reorder {
            tab_id: tab_id("home")?,
            to_index: 2,
        },
    );
    assert_eq!(pinned_result, Err(RouterError::CannotReorderPinnedTab));

    let index_zero_result = reduce_tab_workspace(
        &workspace,
        TabWorkspaceEvent::Reorder {
            tab_id: tab_id("one")?,
            to_index: 0,
        },
    );
    assert_eq!(
        index_zero_result,
        Err(RouterError::InvalidTabIndex {
            index: 0,
            tab_count: 4,
        })
    );
    Ok(())
}

#[test]
fn select_next_and_previous_wrap_around() -> Result<(), Box<dyn std::error::Error>> {
    let workspace = home_workspace()?;
    let workspace = open(&workspace, "one", "One", "/one", TabPlacement::End)?;
    let workspace = open(&workspace, "two", "Two", "/two", TabPlacement::End)?;

    let (workspace, _) = reduce_ok(&workspace, TabWorkspaceEvent::SelectNext)?;
    assert_eq!(active_id(&workspace)?, Some("home".to_owned()));

    let (workspace, _) = reduce_ok(&workspace, TabWorkspaceEvent::SelectPrevious)?;
    assert_eq!(active_id(&workspace)?, Some("two".to_owned()));

    let (workspace, _) = reduce_ok(&workspace, TabWorkspaceEvent::SelectNext)?;
    assert_eq!(active_id(&workspace)?, Some("home".to_owned()));
    Ok(())
}

#[test]
fn navigation_events_change_only_the_active_tab() -> Result<(), Box<dyn std::error::Error>> {
    let workspace = home_workspace()?;
    let workspace = open(&workspace, "one", "One", "/one", TabPlacement::End)?;
    let workspace = open(&workspace, "two", "Two", "/two", TabPlacement::End)?;

    let (workspace, _) = reduce_ok(
        &workspace,
        TabWorkspaceEvent::Navigate {
            event: NavigationEvent::Push {
                route: route("/two/detail")?,
            },
        },
    )?;
    assert_eq!(active_route(&workspace, "two")?, route("/two/detail")?);
    assert_eq!(active_route(&workspace, "one")?, route("/one")?);
    assert_eq!(active_route(&workspace, "home")?, route("/home")?);

    let (workspace, _) = reduce_ok(
        &workspace,
        TabWorkspaceEvent::Navigate {
            event: NavigationEvent::Back,
        },
    )?;
    assert_eq!(active_route(&workspace, "two")?, route("/two")?);
    assert_eq!(active_route(&workspace, "one")?, route("/one")?);
    assert_eq!(active_route(&workspace, "home")?, route("/home")?);
    Ok(())
}

#[test]
fn deep_link_focus_existing_selects_an_existing_matching_tab()
-> Result<(), Box<dyn std::error::Error>> {
    let workspace = home_workspace()?;
    let workspace = open(&workspace, "one", "One", "/shared", TabPlacement::End)?;
    let workspace = open(&workspace, "two", "Two", "/two", TabPlacement::End)?;

    let (workspace, _) = reduce_ok(
        &workspace,
        TabWorkspaceEvent::OpenDeepLink {
            tab_id: tab_id("new")?,
            title: "New".to_owned(),
            route: route("/shared")?,
            policy: DeepLinkTabPolicy::FocusExisting,
            placement: TabPlacement::End,
        },
    )?;
    assert_eq!(tab_ids(&workspace)?, vec!["home", "one", "two"]);
    assert_eq!(active_id(&workspace)?, Some("one".to_owned()));
    Ok(())
}

#[test]
fn deep_link_focus_existing_opens_a_new_tab_without_a_match()
-> Result<(), Box<dyn std::error::Error>> {
    let workspace = home_workspace()?;
    let workspace = open(&workspace, "one", "One", "/one", TabPlacement::End)?;

    let (workspace, _) = reduce_ok(
        &workspace,
        TabWorkspaceEvent::OpenDeepLink {
            tab_id: tab_id("linked")?,
            title: "Linked".to_owned(),
            route: route("/linked")?,
            policy: DeepLinkTabPolicy::FocusExisting,
            placement: TabPlacement::End,
        },
    )?;
    assert_eq!(tab_ids(&workspace)?, vec!["home", "one", "linked"]);
    assert_eq!(active_id(&workspace)?, Some("linked".to_owned()));
    assert_eq!(active_route(&workspace, "linked")?, route("/linked")?);
    Ok(())
}

#[test]
fn deep_link_open_new_opens_even_when_another_tab_shows_the_route()
-> Result<(), Box<dyn std::error::Error>> {
    let workspace = home_workspace()?;
    let workspace = open(&workspace, "one", "One", "/shared", TabPlacement::End)?;

    let (workspace, _) = reduce_ok(
        &workspace,
        TabWorkspaceEvent::OpenDeepLink {
            tab_id: tab_id("linked")?,
            title: "Linked".to_owned(),
            route: route("/shared")?,
            policy: DeepLinkTabPolicy::OpenNew,
            placement: TabPlacement::End,
        },
    )?;
    assert_eq!(tab_ids(&workspace)?, vec!["home", "one", "linked"]);
    assert_eq!(active_id(&workspace)?, Some("linked".to_owned()));
    Ok(())
}

#[test]
fn json_round_trip_restores_the_workspace() -> Result<(), Box<dyn std::error::Error>> {
    let workspace = home_workspace()?;
    let workspace = open(&workspace, "one", "One", "/one", TabPlacement::End)?;
    let workspace = reduce_ok(
        &workspace,
        TabWorkspaceEvent::Navigate {
            event: NavigationEvent::Push {
                route: route("/one/detail")?,
            },
        },
    )?
    .0;
    let workspace = reduce_ok(
        &workspace,
        TabWorkspaceEvent::TrackEffect {
            tab_id: tab_id("one")?,
            effect_id: effect_id("pending-effect")?,
        },
    )?
    .0;

    let json = workspace.to_json()?;
    let restored = TabWorkspace::<SerializedRoute>::from_json(&json)?;

    assert_eq!(restored, workspace);
    assert_eq!(tab_ids(&restored)?, vec!["home", "one"]);
    assert_eq!(active_id(&restored)?, Some("one".to_owned()));
    let Some(one_tab) = restored.tab(&tab_id("one")?) else {
        return Err(RouterError::UnknownTab {
            tab_id: "one".to_owned(),
        }
        .into());
    };
    assert_eq!(one_tab.title, "One");
    assert_eq!(active_route(&restored, "one")?, route("/one/detail")?);
    assert_eq!(
        one_tab.outstanding_effects,
        vec![effect_id("pending-effect")?]
    );
    Ok(())
}

#[test]
fn tracking_an_effect_and_closing_its_tab_emits_cancel() -> Result<(), Box<dyn std::error::Error>> {
    let workspace = home_workspace()?;
    let workspace = open(&workspace, "one", "One", "/one", TabPlacement::End)?;
    let workspace = reduce_ok(
        &workspace,
        TabWorkspaceEvent::TrackEffect {
            tab_id: tab_id("one")?,
            effect_id: effect_id("work")?,
        },
    )?
    .0;

    let (workspace, effects) = reduce_ok(
        &workspace,
        TabWorkspaceEvent::Close {
            tab_id: tab_id("one")?,
        },
    )?;
    assert_eq!(tab_ids(&workspace)?, vec!["home"]);
    assert_eq!(
        effects,
        vec![TabWorkspaceEffect::Cancel {
            effect_id: effect_id("work")?,
        }]
    );
    Ok(())
}

#[test]
fn duplicate_and_unknown_tab_ids_fail() -> Result<(), Box<dyn std::error::Error>> {
    let workspace = home_workspace()?;
    let workspace = open(&workspace, "one", "One", "/one", TabPlacement::End)?;

    let duplicate = reduce_tab_workspace(
        &workspace,
        TabWorkspaceEvent::Open {
            tab_id: tab_id("one")?,
            title: "Duplicate".to_owned(),
            root: route("/duplicate")?,
            placement: TabPlacement::End,
        },
    );
    assert_eq!(
        duplicate,
        Err(RouterError::DuplicateTabId {
            tab_id: "one".to_owned(),
        })
    );

    let unknown_select = reduce_tab_workspace(
        &workspace,
        TabWorkspaceEvent::Select {
            tab_id: tab_id("missing")?,
        },
    );
    assert_eq!(
        unknown_select,
        Err(RouterError::UnknownTab {
            tab_id: "missing".to_owned(),
        })
    );

    let unknown_close = reduce_tab_workspace(
        &workspace,
        TabWorkspaceEvent::Close {
            tab_id: tab_id("missing")?,
        },
    );
    assert_eq!(
        unknown_close,
        Err(RouterError::UnknownTab {
            tab_id: "missing".to_owned(),
        })
    );
    Ok(())
}
