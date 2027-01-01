use std::path::PathBuf;

use aid_mvvm_core::EffectId;
use aid_mvvm_core::testing::{
    GoldenInput, GoldenSequence, parse_golden_sequence, record_golden_sequence,
    replay_golden_sequence, serialize_golden_sequence,
};

use super::super::effect::ItemsEffect;
use super::super::event::ItemsEvent;
use super::super::reducer::ItemsReducer;
use super::super::routes::ItemsNavigationState;
use super::super::state::{ItemDetail, ItemSummary, ItemsError, ItemsState};
use super::super::tabs::{home_tab_id, item_tab_id};
use crate::config::SampleConfig;

type ItemsGoldenSequence =
    GoldenSequence<ItemsState, ItemsEvent, ItemsEffect, ItemsNavigationState, ItemsError>;

fn test_config() -> SampleConfig {
    SampleConfig {
        api_base_url: "https://example.test".to_owned(),
        environment: "test".to_owned(),
        max_items: 10,
    }
}

fn effect_id(value: &str) -> EffectId {
    EffectId {
        value: value.to_owned(),
    }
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

fn navigation_projection(
    _nav: &ItemsNavigationState,
    state: &ItemsState,
    _effects: &[ItemsEffect],
) -> ItemsNavigationState {
    state.navigation.clone()
}

fn fixtures_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("fixtures/items")
}

fn verify_golden_file(
    reducer: ItemsReducer,
    path: PathBuf,
    next_navigation: fn(&ItemsNavigationState, &ItemsState, &[ItemsEffect]) -> ItemsNavigationState,
) -> Result<(), Box<dyn std::error::Error>> {
    let json = std::fs::read_to_string(&path)
        .map_err(|err| format!("failed to read golden file {}: {err}", path.display()))?;
    let sequence: ItemsGoldenSequence = parse_golden_sequence(&json)
        .map_err(|err| format!("failed to parse golden file {}: {err}", path.display()))?;
    replay_golden_sequence(reducer, &sequence, next_navigation)
        .map_err(|err| format!("golden replay failed: {err}"))?;
    Ok(())
}

fn update_golden_file(
    path: PathBuf,
    sequence: &ItemsGoldenSequence,
) -> Result<(), Box<dyn std::error::Error>> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|err| format!("failed to create {}: {err}", parent.display()))?;
    }
    let json = serialize_golden_sequence(sequence)
        .map_err(|err| format!("failed to serialize golden sequence: {err}"))?;
    std::fs::write(&path, json)
        .map_err(|err| format!("failed to write golden file {}: {err}", path.display()))?;
    Ok(())
}

pub fn build_list_detail_flow_sequence() -> ItemsGoldenSequence {
    let reducer = ItemsReducer::new(test_config());
    let initial_state = reducer.initial_state();
    let initial_navigation = initial_state.navigation.clone();
    record_golden_sequence(
        reducer,
        "list_detail_flow_sequence",
        None,
        initial_state,
        initial_navigation,
        vec![
            (
                Some("load list".to_owned()),
                GoldenInput::Event {
                    event: ItemsEvent::LoadList,
                },
            ),
            (
                Some("list loaded".to_owned()),
                GoldenInput::EffectResult {
                    effect_id: effect_id("fetch-items-list-1"),
                    event: ItemsEvent::ListLoaded {
                        items: vec![summary("item-1"), summary("item-2")],
                    },
                },
            ),
            (
                Some("open item".to_owned()),
                GoldenInput::Event {
                    event: ItemsEvent::OpenItem {
                        item_id: "item-1".to_owned(),
                    },
                },
            ),
            (
                Some("detail loaded".to_owned()),
                GoldenInput::EffectResult {
                    effect_id: effect_id("fetch-item-detail-2"),
                    event: ItemsEvent::DetailLoaded {
                        item: detail("item-1"),
                    },
                },
            ),
            (
                Some("select home tab".to_owned()),
                GoldenInput::Event {
                    event: ItemsEvent::SelectTab {
                        tab_id: home_tab_id(),
                    },
                },
            ),
        ],
        navigation_projection,
    )
}

pub fn build_empty_and_error_states_sequence() -> ItemsGoldenSequence {
    let reducer = ItemsReducer::new(test_config());
    let initial_state = reducer.initial_state();
    let initial_navigation = initial_state.navigation.clone();
    record_golden_sequence(
        reducer,
        "empty_and_error_states_sequence",
        None,
        initial_state,
        initial_navigation,
        vec![
            (
                Some("load list".to_owned()),
                GoldenInput::Event {
                    event: ItemsEvent::LoadList,
                },
            ),
            (
                Some("list loaded empty".to_owned()),
                GoldenInput::EffectResult {
                    effect_id: effect_id("fetch-items-list-1"),
                    event: ItemsEvent::ListLoaded { items: Vec::new() },
                },
            ),
            (
                Some("reload list".to_owned()),
                GoldenInput::Event {
                    event: ItemsEvent::LoadList,
                },
            ),
            (
                Some("list load failed".to_owned()),
                GoldenInput::EffectResult {
                    effect_id: effect_id("fetch-items-list-2"),
                    event: ItemsEvent::ListLoadFailed {
                        message: "list failed".to_owned(),
                    },
                },
            ),
            (
                Some("open item".to_owned()),
                GoldenInput::Event {
                    event: ItemsEvent::OpenItem {
                        item_id: "item-1".to_owned(),
                    },
                },
            ),
            (
                Some("detail load failed".to_owned()),
                GoldenInput::EffectResult {
                    effect_id: effect_id("fetch-item-detail-3"),
                    event: ItemsEvent::DetailLoadFailed {
                        item_id: "item-1".to_owned(),
                        message: "detail failed".to_owned(),
                    },
                },
            ),
        ],
        navigation_projection,
    )
}

pub fn build_deep_link_stale_and_close_sequence() -> ItemsGoldenSequence {
    let reducer = ItemsReducer::new(test_config());
    let initial_state = reducer.initial_state();
    let initial_navigation = initial_state.navigation.clone();
    record_golden_sequence(
        reducer,
        "deep_link_stale_and_close_sequence",
        None,
        initial_state,
        initial_navigation,
        vec![
            (
                Some("open deep link".to_owned()),
                GoldenInput::Event {
                    event: ItemsEvent::OpenDeepLink {
                        url: "aid://items/detail?id=item-2".to_owned(),
                    },
                },
            ),
            (
                Some("stale effect result ignored".to_owned()),
                GoldenInput::EffectResult {
                    effect_id: effect_id("stale-effect-999"),
                    event: ItemsEvent::DetailLoaded {
                        item: detail("item-2"),
                    },
                },
            ),
            (Some("close screen".to_owned()), GoldenInput::CloseScreen),
            (
                Some("late effect result ignored after close".to_owned()),
                GoldenInput::EffectResult {
                    effect_id: effect_id("fetch-item-detail-1"),
                    event: ItemsEvent::DetailLoaded {
                        item: detail("item-2"),
                    },
                },
            ),
        ],
        navigation_projection,
    )
}

pub fn build_rejected_event_errors_sequence() -> ItemsGoldenSequence {
    let reducer = ItemsReducer::new(test_config());
    let initial_state = reducer.initial_state();
    let initial_navigation = initial_state.navigation.clone();
    record_golden_sequence(
        reducer,
        "rejected_event_errors_sequence",
        None,
        initial_state,
        initial_navigation,
        vec![
            (
                Some("load list".to_owned()),
                GoldenInput::Event {
                    event: ItemsEvent::LoadList,
                },
            ),
            (
                Some("list loaded".to_owned()),
                GoldenInput::EffectResult {
                    effect_id: effect_id("fetch-items-list-1"),
                    event: ItemsEvent::ListLoaded {
                        items: vec![summary("item-1"), summary("item-2")],
                    },
                },
            ),
            (
                Some("open item with empty identifier".to_owned()),
                GoldenInput::Event {
                    event: ItemsEvent::OpenItem {
                        item_id: String::new(),
                    },
                },
            ),
            (
                Some("open unsupported deep link".to_owned()),
                GoldenInput::Event {
                    event: ItemsEvent::OpenDeepLink {
                        url: "aid://items/unknown?id=item-1".to_owned(),
                    },
                },
            ),
            (
                Some("reload list".to_owned()),
                GoldenInput::Event {
                    event: ItemsEvent::LoadList,
                },
            ),
            (
                Some("list loaded again".to_owned()),
                GoldenInput::EffectResult {
                    effect_id: effect_id("fetch-items-list-2"),
                    event: ItemsEvent::ListLoaded {
                        items: vec![summary("item-1"), summary("item-2")],
                    },
                },
            ),
        ],
        navigation_projection,
    )
}

pub fn build_document_tabs_sequence() -> Result<ItemsGoldenSequence, Box<dyn std::error::Error>> {
    let reducer = ItemsReducer::new(test_config());
    let initial_state = reducer.initial_state();
    let initial_navigation = initial_state.navigation.clone();
    Ok(record_golden_sequence(
        reducer,
        "document_tabs_sequence",
        None,
        initial_state,
        initial_navigation,
        vec![
            (
                Some("select pinned home tab".to_owned()),
                GoldenInput::Event {
                    event: ItemsEvent::SelectTab {
                        tab_id: home_tab_id(),
                    },
                },
            ),
            (
                Some("load list".to_owned()),
                GoldenInput::Event {
                    event: ItemsEvent::LoadList,
                },
            ),
            (
                Some("list loaded".to_owned()),
                GoldenInput::EffectResult {
                    effect_id: effect_id("fetch-items-list-1"),
                    event: ItemsEvent::ListLoaded {
                        items: vec![summary("item-1"), summary("item-2"), summary("item-3")],
                    },
                },
            ),
            (
                Some("open item detail tab".to_owned()),
                GoldenInput::Event {
                    event: ItemsEvent::OpenItem {
                        item_id: "item-1".to_owned(),
                    },
                },
            ),
            (
                Some("detail loaded".to_owned()),
                GoldenInput::EffectResult {
                    effect_id: effect_id("fetch-item-detail-2"),
                    event: ItemsEvent::DetailLoaded {
                        item: detail("item-1"),
                    },
                },
            ),
            (
                Some("open same item focuses existing tab".to_owned()),
                GoldenInput::Event {
                    event: ItemsEvent::OpenItem {
                        item_id: "item-1".to_owned(),
                    },
                },
            ),
            (
                Some("detail loaded again".to_owned()),
                GoldenInput::EffectResult {
                    effect_id: effect_id("fetch-item-detail-3"),
                    event: ItemsEvent::DetailLoaded {
                        item: detail("item-1"),
                    },
                },
            ),
            (
                Some("open second item detail tab".to_owned()),
                GoldenInput::Event {
                    event: ItemsEvent::OpenItem {
                        item_id: "item-2".to_owned(),
                    },
                },
            ),
            (
                Some("second detail loaded".to_owned()),
                GoldenInput::EffectResult {
                    effect_id: effect_id("fetch-item-detail-4"),
                    event: ItemsEvent::DetailLoaded {
                        item: detail("item-2"),
                    },
                },
            ),
            (
                Some("select a tab".to_owned()),
                GoldenInput::Event {
                    event: ItemsEvent::SelectTab {
                        tab_id: item_tab_id("item-1")?,
                    },
                },
            ),
            (
                Some("reorder a tab".to_owned()),
                GoldenInput::Event {
                    event: ItemsEvent::ReorderTab {
                        tab_id: item_tab_id("item-2")?,
                        to_index: 1,
                    },
                },
            ),
            (
                Some("select next tab".to_owned()),
                GoldenInput::Event {
                    event: ItemsEvent::SelectNextTab,
                },
            ),
            (
                Some("select previous tab".to_owned()),
                GoldenInput::Event {
                    event: ItemsEvent::SelectPreviousTab,
                },
            ),
            (
                Some("deep link focuses existing tab".to_owned()),
                GoldenInput::Event {
                    event: ItemsEvent::OpenDeepLink {
                        url: "aid://items/detail?id=item-1".to_owned(),
                    },
                },
            ),
            (
                Some("deep link detail loaded".to_owned()),
                GoldenInput::EffectResult {
                    effect_id: effect_id("fetch-item-detail-5"),
                    event: ItemsEvent::DetailLoaded {
                        item: detail("item-1"),
                    },
                },
            ),
            (
                Some("deep link opens new item tab".to_owned()),
                GoldenInput::Event {
                    event: ItemsEvent::OpenDeepLink {
                        url: "aid://items/detail?id=item-3".to_owned(),
                    },
                },
            ),
            (
                Some("new deep link detail loaded".to_owned()),
                GoldenInput::EffectResult {
                    effect_id: effect_id("fetch-item-detail-6"),
                    event: ItemsEvent::DetailLoaded {
                        item: detail("item-3"),
                    },
                },
            ),
            (
                Some("close a tab".to_owned()),
                GoldenInput::Event {
                    event: ItemsEvent::CloseTab {
                        tab_id: item_tab_id("item-2")?,
                    },
                },
            ),
            (
                Some("close other tabs".to_owned()),
                GoldenInput::Event {
                    event: ItemsEvent::CloseOtherTabs {
                        tab_id: item_tab_id("item-3")?,
                    },
                },
            ),
            (
                Some("back on detail tab cannot pop root".to_owned()),
                GoldenInput::Event {
                    event: ItemsEvent::Back,
                },
            ),
            (
                Some("list deep link selects home".to_owned()),
                GoldenInput::Event {
                    event: ItemsEvent::OpenDeepLink {
                        url: "aid://items".to_owned(),
                    },
                },
            ),
        ],
        navigation_projection,
    ))
}

#[test]
fn list_detail_flow_fixture_verifies() -> Result<(), Box<dyn std::error::Error>> {
    verify_golden_file(
        ItemsReducer::new(test_config()),
        fixtures_dir().join("list_detail_flow_sequence.json"),
        navigation_projection,
    )
}

#[test]
fn document_tabs_fixture_verifies() -> Result<(), Box<dyn std::error::Error>> {
    verify_golden_file(
        ItemsReducer::new(test_config()),
        fixtures_dir().join("document_tabs_sequence.json"),
        navigation_projection,
    )
}

#[test]
fn empty_and_error_states_fixture_verifies() -> Result<(), Box<dyn std::error::Error>> {
    verify_golden_file(
        ItemsReducer::new(test_config()),
        fixtures_dir().join("empty_and_error_states_sequence.json"),
        navigation_projection,
    )
}

#[test]
fn deep_link_stale_and_close_fixture_verifies() -> Result<(), Box<dyn std::error::Error>> {
    verify_golden_file(
        ItemsReducer::new(test_config()),
        fixtures_dir().join("deep_link_stale_and_close_sequence.json"),
        navigation_projection,
    )
}

#[test]
fn rejected_event_errors_fixture_verifies() -> Result<(), Box<dyn std::error::Error>> {
    verify_golden_file(
        ItemsReducer::new(test_config()),
        fixtures_dir().join("rejected_event_errors_sequence.json"),
        navigation_projection,
    )
}

#[test]
fn replay_catches_mismatch() -> Result<(), Box<dyn std::error::Error>> {
    let mut sequence = build_list_detail_flow_sequence();
    let Some(first) = sequence.steps.first_mut() else {
        return Err("expected at least one step".into());
    };
    first.expected.ignored = !first.expected.ignored;
    let result = replay_golden_sequence(
        ItemsReducer::new(test_config()),
        &sequence,
        navigation_projection,
    );
    assert!(result.is_err());
    Ok(())
}

#[test]
#[ignore = "explicit developer command; run via scripts/update-goldens.sh"]
fn update_items_golden_fixtures() -> Result<(), Box<dyn std::error::Error>> {
    if std::env::var("AID_MVVM_UPDATE_GOLDENS").as_deref() != Ok("1") {
        return Err("AID_MVVM_UPDATE_GOLDENS must be set to 1".into());
    }
    let dir = fixtures_dir();
    update_golden_file(
        dir.join("list_detail_flow_sequence.json"),
        &build_list_detail_flow_sequence(),
    )?;
    update_golden_file(
        dir.join("empty_and_error_states_sequence.json"),
        &build_empty_and_error_states_sequence(),
    )?;
    update_golden_file(
        dir.join("deep_link_stale_and_close_sequence.json"),
        &build_deep_link_stale_and_close_sequence(),
    )?;
    update_golden_file(
        dir.join("rejected_event_errors_sequence.json"),
        &build_rejected_event_errors_sequence(),
    )?;
    update_golden_file(
        dir.join("document_tabs_sequence.json"),
        &build_document_tabs_sequence()?,
    )?;
    update_golden_file(
        dir.join("hierarchy_cold_start_deepest_sequence.json"),
        &super::hierarchy_sequences::build_hierarchy_cold_start_deepest_sequence(),
    )?;
    update_golden_file(
        dir.join("hierarchy_replaced_deep_link_sequence.json"),
        &super::hierarchy_sequences::build_hierarchy_replaced_deep_link_sequence(),
    )?;
    update_golden_file(
        dir.join("hierarchy_back_after_load_sequence.json"),
        &super::hierarchy_sequences::build_hierarchy_back_after_load_sequence(),
    )?;
    update_golden_file(
        dir.join("hierarchy_back_before_ancestors_sequence.json"),
        &super::hierarchy_sequences::build_hierarchy_back_before_ancestors_sequence(),
    )?;
    update_golden_file(
        dir.join("hierarchy_out_of_order_results_sequence.json"),
        &super::hierarchy_sequences::build_hierarchy_out_of_order_results_sequence(),
    )?;
    update_golden_file(
        dir.join("hierarchy_empty_error_retry_sequence.json"),
        &super::hierarchy_sequences::build_hierarchy_empty_error_retry_sequence(),
    )?;
    update_golden_file(
        dir.join("hierarchy_cancel_then_late_result_sequence.json"),
        &super::hierarchy_sequences::build_hierarchy_cancel_then_late_result_sequence(),
    )?;
    update_golden_file(
        dir.join("hierarchy_invalid_links_sequence.json"),
        &super::hierarchy_sequences::build_hierarchy_invalid_links_sequence(),
    )?;
    update_golden_file(
        dir.join("hierarchy_document_tabs_sequence.json"),
        &super::hierarchy_sequences::build_hierarchy_document_tabs_sequence(),
    )?;
    update_golden_file(
        dir.join("hierarchy_tab_restore_sequence.json"),
        &super::hierarchy_sequences::build_hierarchy_tab_restore_sequence(),
    )?;
    Ok(())
}
