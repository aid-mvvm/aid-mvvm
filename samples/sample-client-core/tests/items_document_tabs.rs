//! Integration tests for document-tab behavior in the items feature.
//!
//! These tests exercise opening and focusing item detail tabs, deep links,
//! tab selection and ordering, closing rules, and navigation scoped to the
//! active tab through the items reducer.

use aid_mvvm_core::Reducer;
use aid_mvvm_router::NavigationEvent;
use sample_client_core::config::SampleConfig;
use sample_client_core::features::items::event::ItemsEvent;
use sample_client_core::features::items::reducer::ItemsReducer;
use sample_client_core::features::items::routes::{ItemsNavigationAction, ItemsRoute};
use sample_client_core::features::items::state::ItemsState;
use sample_client_core::features::items::tabs::{home_tab_id, item_tab_id};

fn test_config() -> SampleConfig {
    SampleConfig {
        api_base_url: "https://example.test".to_owned(),
        environment: "test".to_owned(),
        max_items: 10,
    }
}

fn reducer() -> ItemsReducer {
    ItemsReducer::new(test_config())
}

fn apply(
    reducer: &ItemsReducer,
    state: &ItemsState,
    event: ItemsEvent,
) -> Result<ItemsState, Box<dyn std::error::Error>> {
    Ok(reducer.reduce(state, event)?.state)
}

fn open_item(
    reducer: &ItemsReducer,
    state: &ItemsState,
    item_id: &str,
) -> Result<ItemsState, Box<dyn std::error::Error>> {
    apply(
        reducer,
        state,
        ItemsEvent::OpenItem {
            item_id: item_id.to_owned(),
        },
    )
}

fn tab_ids(state: &ItemsState) -> Vec<String> {
    state
        .tabs
        .tabs
        .iter()
        .map(|tab| tab.id.value.clone())
        .collect()
}

fn active_tab_id(state: &ItemsState) -> Result<String, Box<dyn std::error::Error>> {
    state
        .tabs
        .active_tab
        .as_ref()
        .map(|tab_id| tab_id.value.clone())
        .ok_or_else(|| -> Box<dyn std::error::Error> { "expected an active tab".into() })
}

#[test]
fn initial_state_has_pinned_home_tab_on_items_list() -> Result<(), Box<dyn std::error::Error>> {
    let state = reducer().initial_state();
    assert_eq!(state.tabs.tabs.len(), 1);
    assert!(state.tabs.tabs[0].pinned);
    assert_eq!(state.tabs.tabs[0].id, home_tab_id());
    assert_eq!(
        state.tabs.tabs[0].navigation.current_route,
        ItemsRoute::List
    );
    assert_eq!(state.navigation.current_route, ItemsRoute::List);
    assert_eq!(active_tab_id(&state)?, "home");
    Ok(())
}

#[test]
fn opening_an_item_opens_a_detail_document_tab() -> Result<(), Box<dyn std::error::Error>> {
    let reducer = reducer();
    let state = open_item(&reducer, &reducer.initial_state(), "item-1")?;
    assert_eq!(tab_ids(&state), vec!["home", "item:item-1"]);
    assert_eq!(active_tab_id(&state)?, "item:item-1");
    assert_eq!(
        state.navigation.current_route,
        ItemsRoute::Detail {
            item_id: "item-1".to_owned()
        }
    );
    assert_eq!(
        state.tabs.tabs[1].navigation.current_route,
        ItemsRoute::Detail {
            item_id: "item-1".to_owned()
        }
    );
    assert_eq!(
        state.tabs.tabs[0].navigation.current_route,
        ItemsRoute::List
    );
    Ok(())
}

#[test]
fn opening_the_same_item_again_focuses_the_existing_tab() -> Result<(), Box<dyn std::error::Error>>
{
    let reducer = reducer();
    let state = open_item(&reducer, &reducer.initial_state(), "item-1")?;
    let state = open_item(&reducer, &state, "item-2")?;
    let state = open_item(&reducer, &state, "item-1")?;
    assert_eq!(tab_ids(&state), vec!["home", "item:item-1", "item:item-2"]);
    assert_eq!(active_tab_id(&state)?, "item:item-1");
    Ok(())
}

#[test]
fn deep_link_focuses_an_existing_item_tab() -> Result<(), Box<dyn std::error::Error>> {
    let reducer = reducer();
    let state = open_item(&reducer, &reducer.initial_state(), "item-1")?;
    let state = open_item(&reducer, &state, "item-2")?;
    let state = apply(
        &reducer,
        &state,
        ItemsEvent::OpenDeepLink {
            url: "aid://items/detail?id=item-1".to_owned(),
        },
    )?;
    assert_eq!(tab_ids(&state), vec!["home", "item:item-1", "item:item-2"]);
    assert_eq!(active_tab_id(&state)?, "item:item-1");
    assert_eq!(
        state.navigation.current_route,
        ItemsRoute::Detail {
            item_id: "item-1".to_owned()
        }
    );
    Ok(())
}

#[test]
fn deep_link_opens_a_new_item_tab() -> Result<(), Box<dyn std::error::Error>> {
    let reducer = reducer();
    let state = apply(
        &reducer,
        &reducer.initial_state(),
        ItemsEvent::OpenDeepLink {
            url: "aid://items/detail?id=item-3".to_owned(),
        },
    )?;
    assert_eq!(tab_ids(&state), vec!["home", "item:item-3"]);
    assert_eq!(active_tab_id(&state)?, "item:item-3");
    Ok(())
}

#[test]
fn selecting_a_tab_makes_it_active() -> Result<(), Box<dyn std::error::Error>> {
    let reducer = reducer();
    let state = open_item(&reducer, &reducer.initial_state(), "item-1")?;
    let state = apply(
        &reducer,
        &state,
        ItemsEvent::SelectTab {
            tab_id: home_tab_id(),
        },
    )?;
    assert_eq!(active_tab_id(&state)?, "home");
    assert_eq!(state.navigation.current_route, ItemsRoute::List);
    let state = apply(
        &reducer,
        &state,
        ItemsEvent::SelectTab {
            tab_id: item_tab_id("item-1")?,
        },
    )?;
    assert_eq!(active_tab_id(&state)?, "item:item-1");
    Ok(())
}

#[test]
fn closing_a_tab_removes_it() -> Result<(), Box<dyn std::error::Error>> {
    let reducer = reducer();
    let state = open_item(&reducer, &reducer.initial_state(), "item-1")?;
    let state = open_item(&reducer, &state, "item-2")?;
    let state = apply(
        &reducer,
        &state,
        ItemsEvent::CloseTab {
            tab_id: item_tab_id("item-1")?,
        },
    )?;
    assert_eq!(tab_ids(&state), vec!["home", "item:item-2"]);
    Ok(())
}

#[test]
fn closing_other_tabs_keeps_only_the_selected_tab() -> Result<(), Box<dyn std::error::Error>> {
    let reducer = reducer();
    let state = open_item(&reducer, &reducer.initial_state(), "item-1")?;
    let state = open_item(&reducer, &state, "item-2")?;
    let state = apply(
        &reducer,
        &state,
        ItemsEvent::CloseOtherTabs {
            tab_id: item_tab_id("item-1")?,
        },
    )?;
    assert_eq!(tab_ids(&state), vec!["home", "item:item-1"]);
    assert_eq!(active_tab_id(&state)?, "item:item-1");
    Ok(())
}

#[test]
fn reordering_a_tab_changes_tab_order() -> Result<(), Box<dyn std::error::Error>> {
    let reducer = reducer();
    let state = open_item(&reducer, &reducer.initial_state(), "item-1")?;
    let state = open_item(&reducer, &state, "item-2")?;
    let state = apply(
        &reducer,
        &state,
        ItemsEvent::ReorderTab {
            tab_id: item_tab_id("item-2")?,
            to_index: 1,
        },
    )?;
    assert_eq!(tab_ids(&state), vec!["home", "item:item-2", "item:item-1"]);
    Ok(())
}

#[test]
fn selecting_next_and_previous_tabs_moves_activation() -> Result<(), Box<dyn std::error::Error>> {
    let reducer = reducer();
    let state = open_item(&reducer, &reducer.initial_state(), "item-1")?;
    let state = open_item(&reducer, &state, "item-2")?;
    let state = apply(
        &reducer,
        &state,
        ItemsEvent::SelectTab {
            tab_id: home_tab_id(),
        },
    )?;
    let state = apply(&reducer, &state, ItemsEvent::SelectNextTab)?;
    assert_eq!(active_tab_id(&state)?, "item:item-1");
    let state = apply(&reducer, &state, ItemsEvent::SelectNextTab)?;
    assert_eq!(active_tab_id(&state)?, "item:item-2");
    let state = apply(&reducer, &state, ItemsEvent::SelectPreviousTab)?;
    assert_eq!(active_tab_id(&state)?, "item:item-1");
    Ok(())
}

#[test]
fn closing_the_pinned_home_tab_fails() -> Result<(), Box<dyn std::error::Error>> {
    let reducer = reducer();
    let result = reducer.reduce(
        &reducer.initial_state(),
        ItemsEvent::CloseTab {
            tab_id: home_tab_id(),
        },
    );
    match result {
        Err(error) => {
            let rendered = format!("{error:?}").to_lowercase();
            assert!(
                rendered.contains("pinned") || rendered.contains("home"),
                "expected a pinned-tab error, got {error:?}"
            );
            Ok(())
        }
        Ok(_) => Err("expected closing the pinned home tab to fail".into()),
    }
}

#[test]
fn navigation_applies_only_to_the_active_tab() -> Result<(), Box<dyn std::error::Error>> {
    let reducer = reducer();
    let state = open_item(&reducer, &reducer.initial_state(), "item-1")?;
    let state = apply(
        &reducer,
        &state,
        ItemsEvent::Navigate {
            action: ItemsNavigationAction::Push {
                route: ItemsRoute::Detail {
                    item_id: "item-2".to_owned(),
                },
            },
        },
    )?;
    assert_eq!(
        state.tabs.tabs[0].navigation.current_route,
        ItemsRoute::List
    );
    assert_eq!(
        state.tabs.tabs[1].navigation.current_route,
        ItemsRoute::Detail {
            item_id: "item-2".to_owned()
        }
    );
    assert_eq!(state.tabs.tabs[1].navigation.active_stack.len(), 2);
    assert_eq!(
        state.navigation.current_route,
        ItemsRoute::Detail {
            item_id: "item-2".to_owned()
        }
    );
    Ok(())
}

#[test]
fn back_on_a_detail_tab_with_only_its_root_fails() -> Result<(), Box<dyn std::error::Error>> {
    let reducer = reducer();
    let state = open_item(&reducer, &reducer.initial_state(), "item-1")?;
    let result = reducer.reduce(&state, ItemsEvent::Back);
    match result {
        Err(error) => {
            let rendered = format!("{error:?}").to_lowercase();
            assert!(
                rendered.contains("pop") || rendered.contains("root"),
                "expected a cannot-pop-root error, got {error:?}"
            );
            Ok(())
        }
        Ok(_) => Err("expected back on a detail-only tab to fail".into()),
    }
}

#[test]
fn navigation_event_push_on_home_tab_does_not_change_detail_tab()
-> Result<(), Box<dyn std::error::Error>> {
    let reducer = reducer();
    let state = open_item(&reducer, &reducer.initial_state(), "item-1")?;
    let state = apply(
        &reducer,
        &state,
        ItemsEvent::SelectTab {
            tab_id: home_tab_id(),
        },
    )?;
    let state = apply(
        &reducer,
        &state,
        ItemsEvent::Navigate {
            action: ItemsNavigationAction::Push {
                route: ItemsRoute::Detail {
                    item_id: "item-9".to_owned(),
                },
            },
        },
    )?;
    assert_eq!(
        state.tabs.tabs[1].navigation.current_route,
        ItemsRoute::Detail {
            item_id: "item-1".to_owned()
        }
    );
    assert_eq!(state.tabs.tabs[1].navigation.active_stack.len(), 1);
    assert_eq!(
        state.navigation.current_route,
        ItemsRoute::Detail {
            item_id: "item-9".to_owned()
        }
    );
    let _ = NavigationEvent::<ItemsRoute>::Back;
    Ok(())
}
