use aid_mvvm_core::testing::{verify_reducer_error, verify_reducer_transition};
use aid_mvvm_core::{ApiMethod, ApiResponse, CoreError, EffectId, ResponseParser};
use aid_mvvm_router::{
    ModalPresentation, NavigationState, NavigationTransition, NavigationTransitionKind,
    ResolvedNavigationTransition, RouterError, TransitionDirection,
};

use super::super::effect::ItemsEffect;
use super::super::event::ItemsEvent;
use super::super::reducer::ItemsReducer;
use super::super::routes::{ItemsNavigationAction, ItemsRoute};
use super::super::state::{
    ItemDetail, ItemDetailStatus, ItemSummary, ItemsError, ItemsListStatus, ItemsState,
};
use super::super::tabs::{ItemsDocumentTab, home_tab_id, initial_tab_workspace, item_tab_id};
use crate::config::SampleConfig;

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

fn initial() -> ItemsState {
    reducer().initial_state()
}

fn summary(id: &str) -> ItemSummary {
    ItemSummary {
        id: id.to_owned(),
        title: format!("Title {id}"),
        subtitle: format!("Subtitle {id}"),
    }
}

fn detail(id: &str) -> ItemDetail {
    ItemDetail {
        id: id.to_owned(),
        title: format!("Title {id}"),
        subtitle: format!("Subtitle {id}"),
        body: format!("Body {id}"),
    }
}

fn effect_id(value: &str) -> EffectId {
    EffectId {
        value: value.to_owned(),
    }
}

fn check_transition(
    reducer: &ItemsReducer,
    initial_state: &ItemsState,
    event: ItemsEvent,
    expected_state: ItemsState,
    expected_effects: Vec<ItemsEffect>,
) -> Result<(), Box<dyn std::error::Error>> {
    verify_reducer_transition(
        reducer,
        initial_state,
        event,
        &expected_state,
        &expected_effects,
    )
    .map(|_| ())
    .map_err(|err| format!("{err}"))?;
    Ok(())
}

fn check_error(
    reducer: &ItemsReducer,
    initial_state: &ItemsState,
    event: ItemsEvent,
    expected_error: ItemsError,
) -> Result<(), Box<dyn std::error::Error>> {
    verify_reducer_error(reducer, initial_state, event, &expected_error)
        .map(|_| ())
        .map_err(|err| format!("{err}"))?;
    Ok(())
}

fn expected_fetch_list() -> Result<ItemsEffect, Box<dyn std::error::Error>> {
    let request = aid_mvvm_core::ApiRequest::new(
        effect_id("fetch-items-list-1"),
        ApiMethod::Get,
        "/items?limit=10",
    )?
    .with_header("accept", "application/json")?;
    Ok(ItemsEffect::FetchList {
        effect_id: effect_id("fetch-items-list-1"),
        request,
    })
}

fn expected_fetch_detail(item_id: &str) -> Result<ItemsEffect, Box<dyn std::error::Error>> {
    let request = aid_mvvm_core::ApiRequest::new(
        effect_id("fetch-item-detail-1"),
        ApiMethod::Get,
        format!("/items/{item_id}"),
    )?
    .with_header("accept", "application/json")?;
    Ok(ItemsEffect::FetchDetail {
        effect_id: effect_id("fetch-item-detail-1"),
        item_id: item_id.to_owned(),
        request,
    })
}

fn detail_tab_navigation(
    item_id: &str,
) -> Result<super::super::routes::ItemsNavigationState, Box<dyn std::error::Error>> {
    Ok(super::super::routes::project_navigation(
        &NavigationState::with_root(ItemsRoute::Detail {
            item_id: item_id.to_owned(),
        }),
    ))
}

fn workspace_with_detail_tab(
    item_id: &str,
    detail_status: ItemDetailStatus,
    outstanding_effects: Vec<EffectId>,
) -> Result<super::super::tabs::ItemsTabWorkspace, Box<dyn std::error::Error>> {
    let tab_id = item_tab_id(item_id)?;
    let mut tab = ItemsDocumentTab::new(
        tab_id.clone(),
        item_id.to_owned(),
        detail_tab_navigation(item_id)?,
    );
    tab.detail = detail_status;
    tab.outstanding_effects = outstanding_effects;
    let mut workspace = initial_tab_workspace();
    workspace.tabs.push(tab);
    workspace.active_tab = Some(tab_id);
    Ok(workspace)
}

fn state_with_detail_tab(
    item_id: &str,
    detail_status: ItemDetailStatus,
    outstanding_effects: Vec<EffectId>,
) -> Result<ItemsState, Box<dyn std::error::Error>> {
    let tabs = workspace_with_detail_tab(item_id, detail_status.clone(), outstanding_effects)?;
    let navigation = tabs
        .active()
        .map(|tab| tab.navigation.clone())
        .ok_or_else(|| -> Box<dyn std::error::Error> { "expected an active detail tab".into() })?;
    Ok(ItemsState {
        list: ItemsListStatus::Idle,
        detail: detail_status,
        active_list_effect_id: None,
        active_detail_effect_id: None,
        navigation,
        tabs,
        screen_entries: Vec::new(),
        transition_gallery_requested: None,
    })
}

#[test]
fn load_list_emits_fetch_list_and_sets_loading() -> Result<(), Box<dyn std::error::Error>> {
    let mut expected = initial();
    expected.list = ItemsListStatus::Loading;
    expected.active_list_effect_id = Some(effect_id("fetch-items-list-1"));
    check_transition(
        &reducer(),
        &initial(),
        ItemsEvent::LoadList,
        expected,
        vec![expected_fetch_list()?],
    )
}

#[test]
fn list_loaded_empty_transitions_to_empty_and_clears_effect()
-> Result<(), Box<dyn std::error::Error>> {
    let mut start = initial();
    start.list = ItemsListStatus::Loading;
    start.active_list_effect_id = Some(effect_id("fetch-items-list-1"));
    let mut expected = start.clone();
    expected.list = ItemsListStatus::Empty;
    expected.active_list_effect_id = None;
    check_transition(
        &reducer(),
        &start,
        ItemsEvent::ListLoaded { items: Vec::new() },
        expected,
        Vec::new(),
    )
}

#[test]
fn list_loaded_with_items_transitions_to_loaded_and_clears_effect()
-> Result<(), Box<dyn std::error::Error>> {
    let mut start = initial();
    start.list = ItemsListStatus::Loading;
    start.active_list_effect_id = Some(effect_id("fetch-items-list-1"));
    let items = vec![summary("item-1"), summary("item-2")];
    let mut expected = start.clone();
    expected.list = ItemsListStatus::Loaded {
        items: items.clone(),
    };
    expected.active_list_effect_id = None;
    check_transition(
        &reducer(),
        &start,
        ItemsEvent::ListLoaded { items },
        expected,
        Vec::new(),
    )
}

#[test]
fn list_loaded_truncates_to_max_items() -> Result<(), Box<dyn std::error::Error>> {
    let mut config = test_config();
    config.max_items = 2;
    let mut start = ItemsReducer::new(config.clone()).initial_state();
    start.list = ItemsListStatus::Loading;
    start.active_list_effect_id = Some(effect_id("fetch-items-list-1"));
    let items = vec![summary("item-1"), summary("item-2"), summary("item-3")];
    let mut expected = start.clone();
    expected.list = ItemsListStatus::Loaded {
        items: vec![summary("item-1"), summary("item-2")],
    };
    expected.active_list_effect_id = None;
    check_transition(
        &ItemsReducer::new(config),
        &start,
        ItemsEvent::ListLoaded { items },
        expected,
        Vec::new(),
    )
}

#[test]
fn list_load_failed_transitions_to_error_and_clears_effect()
-> Result<(), Box<dyn std::error::Error>> {
    let mut start = initial();
    start.list = ItemsListStatus::Loading;
    start.active_list_effect_id = Some(effect_id("fetch-items-list-1"));
    let mut expected = start.clone();
    expected.list = ItemsListStatus::Error {
        message: "boom".to_owned(),
    };
    expected.active_list_effect_id = None;
    check_transition(
        &reducer(),
        &start,
        ItemsEvent::ListLoadFailed {
            message: "boom".to_owned(),
        },
        expected,
        Vec::new(),
    )
}

#[test]
fn open_item_opens_detail_document_tab_and_emits_fetch_detail()
-> Result<(), Box<dyn std::error::Error>> {
    let mut expected = state_with_detail_tab(
        "item-1",
        ItemDetailStatus::Loading {
            item_id: "item-1".to_owned(),
        },
        vec![effect_id("fetch-item-detail-1")],
    )?;
    expected.active_detail_effect_id = Some(effect_id("fetch-item-detail-1"));
    let last_transition = ResolvedNavigationTransition {
        sequence_id: 1,
        kind: NavigationTransitionKind::DocumentTabOpen,
        transition: NavigationTransition::PlatformDefault,
        direction: TransitionDirection::Forward,
        modal_presentation: None,
    };
    expected.navigation.last_transition = Some(last_transition.clone());
    expected.tabs.last_transition = Some(last_transition.clone());
    expected.tabs.tabs[1].navigation.last_transition = Some(last_transition);
    assert_eq!(expected.tabs.tabs.len(), 2);
    assert!(expected.tabs.tabs[0].pinned);
    assert_eq!(expected.tabs.tabs[0].id, home_tab_id());
    assert_eq!(
        expected.tabs.tabs[0].navigation.current_route,
        ItemsRoute::List
    );
    assert_eq!(
        expected.tabs.active_tab.as_ref(),
        Some(&item_tab_id("item-1")?)
    );
    assert_eq!(
        expected.navigation.current_route,
        ItemsRoute::Detail {
            item_id: "item-1".to_owned()
        }
    );
    check_transition(
        &reducer(),
        &initial(),
        ItemsEvent::OpenItem {
            item_id: "item-1".to_owned(),
        },
        expected,
        vec![expected_fetch_detail("item-1")?],
    )
}

#[test]
fn open_item_with_blank_id_fails() -> Result<(), Box<dyn std::error::Error>> {
    check_error(
        &reducer(),
        &initial(),
        ItemsEvent::OpenItem {
            item_id: "   ".to_owned(),
        },
        ItemsError::EmptyItemId,
    )
}

#[test]
fn open_item_with_empty_id_fails() -> Result<(), Box<dyn std::error::Error>> {
    check_error(
        &reducer(),
        &initial(),
        ItemsEvent::OpenItem {
            item_id: String::new(),
        },
        ItemsError::EmptyItemId,
    )
}

#[test]
fn load_detail_with_blank_id_fails() -> Result<(), Box<dyn std::error::Error>> {
    check_error(
        &reducer(),
        &initial(),
        ItemsEvent::LoadDetail {
            item_id: " ".to_owned(),
        },
        ItemsError::EmptyItemId,
    )
}

#[test]
fn load_detail_on_detail_tab_tracks_outstanding_effect_and_sets_loading()
-> Result<(), Box<dyn std::error::Error>> {
    let start = state_with_detail_tab("item-9", ItemDetailStatus::Idle, Vec::new())?;
    let mut expected = state_with_detail_tab(
        "item-9",
        ItemDetailStatus::Loading {
            item_id: "item-9".to_owned(),
        },
        vec![effect_id("fetch-item-detail-1")],
    )?;
    expected.active_detail_effect_id = Some(effect_id("fetch-item-detail-1"));
    check_transition(
        &reducer(),
        &start,
        ItemsEvent::LoadDetail {
            item_id: "item-9".to_owned(),
        },
        expected,
        vec![expected_fetch_detail("item-9")?],
    )
}

#[test]
fn detail_loaded_updates_detail_tab_and_clears_outstanding_effect()
-> Result<(), Box<dyn std::error::Error>> {
    let mut start = state_with_detail_tab(
        "item-1",
        ItemDetailStatus::Loading {
            item_id: "item-1".to_owned(),
        },
        vec![effect_id("fetch-item-detail-1")],
    )?;
    start.active_detail_effect_id = Some(effect_id("fetch-item-detail-1"));
    let mut expected = state_with_detail_tab(
        "item-1",
        ItemDetailStatus::Loaded {
            item: detail("item-1"),
        },
        Vec::new(),
    )?;
    expected.active_detail_effect_id = None;
    check_transition(
        &reducer(),
        &start,
        ItemsEvent::DetailLoaded {
            item: detail("item-1"),
        },
        expected,
        Vec::new(),
    )
}

#[test]
fn detail_load_failed_updates_detail_tab_and_clears_outstanding_effect()
-> Result<(), Box<dyn std::error::Error>> {
    let mut start = state_with_detail_tab(
        "item-1",
        ItemDetailStatus::Loading {
            item_id: "item-1".to_owned(),
        },
        vec![effect_id("fetch-item-detail-1")],
    )?;
    start.active_detail_effect_id = Some(effect_id("fetch-item-detail-1"));
    let mut expected = state_with_detail_tab(
        "item-1",
        ItemDetailStatus::Error {
            item_id: "item-1".to_owned(),
            message: "nope".to_owned(),
        },
        Vec::new(),
    )?;
    expected.active_detail_effect_id = None;
    check_transition(
        &reducer(),
        &start,
        ItemsEvent::DetailLoadFailed {
            item_id: "item-1".to_owned(),
            message: "nope".to_owned(),
        },
        expected,
        Vec::new(),
    )
}

#[test]
fn back_on_detail_tab_fails_with_cannot_pop_root() -> Result<(), Box<dyn std::error::Error>> {
    let start = state_with_detail_tab("item-1", ItemDetailStatus::Idle, Vec::new())?;
    check_error(
        &reducer(),
        &start,
        ItemsEvent::Back,
        ItemsError::from(RouterError::CannotPopRoot),
    )
}

#[test]
fn navigate_back_on_detail_tab_fails_with_cannot_pop_root() -> Result<(), Box<dyn std::error::Error>>
{
    let start = state_with_detail_tab("item-1", ItemDetailStatus::Idle, Vec::new())?;
    check_error(
        &reducer(),
        &start,
        ItemsEvent::Navigate {
            action: ItemsNavigationAction::Back,
        },
        ItemsError::from(RouterError::CannotPopRoot),
    )
}

#[test]
fn navigate_present_modal_applies_to_active_tab() -> Result<(), Box<dyn std::error::Error>> {
    let mut expected = initial();
    let pushed = aid_mvvm_router::reduce_navigation(
        &super::super::routes::initial_navigation(),
        aid_mvvm_router::NavigationEvent::PresentModal {
            route: ItemsRoute::Detail {
                item_id: "item-3".to_owned(),
            },
            presentation: ModalPresentation::Sheet,
        },
    )?;
    let projected = super::super::routes::project_navigation(&pushed);
    expected.navigation = projected.clone();
    expected.tabs.tabs[0].navigation = projected;
    let last_transition = ResolvedNavigationTransition {
        sequence_id: 1,
        kind: NavigationTransitionKind::PresentModal,
        transition: NavigationTransition::PlatformDefault,
        direction: TransitionDirection::Forward,
        modal_presentation: Some(ModalPresentation::Sheet),
    };
    expected.navigation.last_transition = Some(last_transition.clone());
    expected.tabs.last_transition = Some(last_transition.clone());
    expected.tabs.tabs[0].navigation.last_transition = Some(last_transition);
    check_transition(
        &reducer(),
        &initial(),
        ItemsEvent::Navigate {
            action: ItemsNavigationAction::PresentModal {
                route: ItemsRoute::Detail {
                    item_id: "item-3".to_owned(),
                },
                presentation: ModalPresentation::Sheet,
            },
        },
        expected,
        Vec::new(),
    )
}

#[test]
fn open_deep_link_detail_opens_detail_document_tab_and_emits_fetch_detail()
-> Result<(), Box<dyn std::error::Error>> {
    let mut expected = state_with_detail_tab(
        "item-2",
        ItemDetailStatus::Loading {
            item_id: "item-2".to_owned(),
        },
        vec![effect_id("fetch-item-detail-1")],
    )?;
    expected.active_detail_effect_id = Some(effect_id("fetch-item-detail-1"));
    let last_transition = ResolvedNavigationTransition {
        sequence_id: 1,
        kind: NavigationTransitionKind::DeepLink,
        transition: NavigationTransition::None,
        direction: TransitionDirection::Neutral,
        modal_presentation: None,
    };
    expected.navigation.last_transition = Some(last_transition.clone());
    expected.tabs.last_transition = Some(last_transition.clone());
    expected.tabs.tabs[1].navigation.last_transition = Some(last_transition);
    assert_eq!(expected.tabs.tabs.len(), 2);
    assert!(expected.tabs.tabs[0].pinned);
    assert_eq!(expected.tabs.tabs[0].id, home_tab_id());
    assert_eq!(
        expected.tabs.active_tab.as_ref(),
        Some(&item_tab_id("item-2")?)
    );
    assert_eq!(
        expected.navigation.current_route,
        ItemsRoute::Detail {
            item_id: "item-2".to_owned()
        }
    );
    check_transition(
        &reducer(),
        &initial(),
        ItemsEvent::OpenDeepLink {
            url: "aid://items/detail?id=item-2".to_owned(),
        },
        expected,
        vec![expected_fetch_detail("item-2")?],
    )
}

#[test]
fn open_deep_link_list_selects_home_tab() -> Result<(), Box<dyn std::error::Error>> {
    let start = state_with_detail_tab("item-1", ItemDetailStatus::Idle, Vec::new())?;
    let mut expected = start.clone();
    expected.tabs.active_tab = Some(home_tab_id());
    expected.navigation = initial().navigation.clone();
    expected.detail = ItemDetailStatus::Idle;
    let last_transition = ResolvedNavigationTransition {
        sequence_id: 1,
        kind: NavigationTransitionKind::DocumentTabSelect,
        transition: NavigationTransition::None,
        direction: TransitionDirection::Neutral,
        modal_presentation: None,
    };
    expected.navigation.last_transition = Some(last_transition.clone());
    expected.tabs.last_transition = Some(last_transition.clone());
    expected.tabs.tabs[0].navigation.last_transition = Some(last_transition);
    check_transition(
        &reducer(),
        &start,
        ItemsEvent::OpenDeepLink {
            url: "aid://items".to_owned(),
        },
        expected,
        Vec::new(),
    )
}

fn api_response(id: &str, status: u16, body: &[u8]) -> ApiResponse {
    ApiResponse {
        effect_id: effect_id(id),
        status,
        headers: Vec::new(),
        body: body.to_vec(),
    }
}

#[test]
fn parse_response_parses_list_json() -> Result<(), Box<dyn std::error::Error>> {
    let body = br#"[{"id":"item-1","title":"Title item-1","subtitle":"Subtitle item-1"}]"#;
    let parsed = reducer().parse_response(&api_response("fetch-items-list-1", 200, body))?;
    assert_eq!(
        parsed,
        ItemsEvent::ListLoaded {
            items: vec![summary("item-1")]
        }
    );
    Ok(())
}

#[test]
fn parse_response_parses_detail_json() -> Result<(), Box<dyn std::error::Error>> {
    let body = br#"{"id":"item-1","title":"Title item-1","subtitle":"Subtitle item-1","body":"Body item-1"}"#;
    let parsed = reducer().parse_response(&api_response("fetch-item-detail-1", 200, body))?;
    assert_eq!(
        parsed,
        ItemsEvent::DetailLoaded {
            item: detail("item-1")
        }
    );
    Ok(())
}

#[test]
fn parse_response_rejects_non_success_status() -> Result<(), Box<dyn std::error::Error>> {
    let result = reducer().parse_response(&api_response("fetch-items-list-1", 500, b"[]"));
    match result {
        Err(CoreError::ResponseParseFailed { .. }) => Ok(()),
        other => Err(format!("expected ResponseParseFailed, got {other:?}").into()),
    }
}

#[test]
fn parse_response_rejects_malformed_json() -> Result<(), Box<dyn std::error::Error>> {
    let result = reducer().parse_response(&api_response("fetch-items-list-1", 200, b"not json"));
    match result {
        Err(CoreError::ResponseParseFailed { .. }) => Ok(()),
        other => Err(format!("expected ResponseParseFailed, got {other:?}").into()),
    }
}

#[test]
fn parse_response_rejects_unknown_effect_id() -> Result<(), Box<dyn std::error::Error>> {
    let result = reducer().parse_response(&api_response("unknown-1", 200, b"[]"));
    match result {
        Err(CoreError::ResponseParseFailed { .. }) => Ok(()),
        other => Err(format!("expected ResponseParseFailed, got {other:?}").into()),
    }
}
