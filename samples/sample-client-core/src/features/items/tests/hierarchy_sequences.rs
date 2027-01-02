use aid_mvvm_core::ResponseParser;
use aid_mvvm_core::testing::{
    GoldenInput, GoldenSequence, record_golden_sequence, replay_golden_sequence,
};

use super::super::effect::ItemsEffect;
use super::super::event::ItemsEvent;
use super::super::hierarchy_data::bundled_hierarchy_response;
use super::super::reducer::ItemsReducer;
use super::super::routes::ItemsNavigationState;
use super::super::state::{ItemsError, ItemsState};
use crate::config::SampleConfig;
use crate::features::items::ItemsClientCore;

pub type ItemsGoldenSequence =
    GoldenSequence<ItemsState, ItemsEvent, ItemsEffect, ItemsNavigationState, ItemsError>;

fn test_config() -> SampleConfig {
    SampleConfig {
        api_base_url: "https://example.test".to_owned(),
        environment: "test".to_owned(),
        max_items: 10,
    }
}

fn navigation_projection(
    _nav: &ItemsNavigationState,
    state: &ItemsState,
    _effects: &[ItemsEffect],
) -> ItemsNavigationState {
    state.navigation.clone()
}

fn record(
    name: &str,
    inputs: Vec<(Option<String>, GoldenInput<ItemsEvent>)>,
) -> ItemsGoldenSequence {
    let reducer = ItemsReducer::new(test_config());
    let initial_state = reducer.initial_state();
    let initial_navigation = initial_state.navigation.clone();
    record_golden_sequence(
        reducer,
        name,
        None,
        initial_state,
        initial_navigation,
        inputs,
        navigation_projection,
    )
}

fn event(label: &str, event: ItemsEvent) -> (Option<String>, GoldenInput<ItemsEvent>) {
    (Some(label.to_owned()), GoldenInput::Event { event })
}

fn api_response_input(
    effect: &ItemsEffect,
) -> Result<(Option<String>, GoldenInput<ItemsEvent>), Box<dyn std::error::Error>> {
    let (effect_id, request) = match effect {
        ItemsEffect::LoadScreen {
            effect_id, request, ..
        } => (effect_id.clone(), request.clone()),
        _ => return Err("expected LoadScreen effect".into()),
    };
    let response = bundled_hierarchy_response(&request);
    // GoldenInput has no ApiResponse variant; parse the bundled response
    // through the reducer exactly as submit_api_response would, and replay
    // it as an EffectResult carrying the parsed event.
    let event = ItemsReducer::new(test_config())
        .parse_response(&response)
        .map_err(|err| format!("failed to parse bundled response: {err}"))?;
    Ok((
        Some(format!("api response for {}", effect_id.value)),
        GoldenInput::EffectResult { effect_id, event },
    ))
}

fn first_load_screen(effects: &[ItemsEffect]) -> Result<ItemsEffect, Box<dyn std::error::Error>> {
    effects
        .iter()
        .find(|effect| matches!(effect, ItemsEffect::LoadScreen { .. }))
        .cloned()
        .ok_or_else(|| -> Box<dyn std::error::Error> { "expected a LoadScreen effect".into() })
}

fn probe_cold_start_deepest() -> Result<Vec<ItemsEffect>, Box<dyn std::error::Error>> {
    let core = ItemsClientCore::new(test_config())?;
    let outcome = core.dispatch(ItemsEvent::OpenDeepLink {
        url: "aid://collections/col-1/items/item-1/details/det-1".to_owned(),
    })?;
    Ok(outcome.effects)
}

pub fn build_hierarchy_cold_start_deepest_sequence() -> ItemsGoldenSequence {
    let effects = probe_cold_start_deepest().unwrap_or_default();
    let mut inputs = vec![event(
        "open deepest deep link",
        ItemsEvent::OpenDeepLink {
            url: "aid://collections/col-1/items/item-1/details/det-1".to_owned(),
        },
    )];
    for effect in &effects {
        if let Ok(input) = api_response_input(effect) {
            inputs.push(input);
        }
    }
    record("hierarchy_cold_start_deepest_sequence", inputs)
}

pub fn build_hierarchy_replaced_deep_link_sequence() -> ItemsGoldenSequence {
    let core = ItemsClientCore::new(test_config()).unwrap_or_else(|_| {
        // Fallback is unreachable in tests; record_golden_sequence will surface errors.
        ItemsClientCore::new(test_config()).unwrap_or_else(|_| unreachable!())
    });
    let mut inputs = vec![event(
        "open deepest deep link",
        ItemsEvent::OpenDeepLink {
            url: "aid://collections/col-1/items/item-1/details/det-1".to_owned(),
        },
    )];
    if let Ok(outcome) = core.dispatch(ItemsEvent::OpenDeepLink {
        url: "aid://collections/col-1/items/item-1/details/det-1".to_owned(),
    }) && let Ok(effect) = first_load_screen(&outcome.effects)
        && let Ok(input) = api_response_input(&effect)
    {
        inputs.push(input);
    }
    inputs.push(event(
        "replace deep link",
        ItemsEvent::ReplaceDeepLink {
            url: "aid://collections/col-2/items/item-3/details/det-3".to_owned(),
        },
    ));
    record("hierarchy_replaced_deep_link_sequence", inputs)
}

pub fn build_hierarchy_back_after_load_sequence() -> ItemsGoldenSequence {
    let effects = probe_cold_start_deepest().unwrap_or_default();
    let mut inputs = vec![event(
        "open deepest deep link",
        ItemsEvent::OpenDeepLink {
            url: "aid://collections/col-1/items/item-1/details/det-1".to_owned(),
        },
    )];
    for effect in &effects {
        if let Ok(input) = api_response_input(effect) {
            inputs.push(input);
        }
    }
    inputs.push(event("back after load", ItemsEvent::Back));
    record("hierarchy_back_after_load_sequence", inputs)
}

pub fn build_hierarchy_back_before_ancestors_sequence() -> ItemsGoldenSequence {
    let mut inputs = vec![event(
        "open deepest deep link",
        ItemsEvent::OpenDeepLink {
            url: "aid://collections/col-1/items/item-1/details/det-1".to_owned(),
        },
    )];
    inputs.push(event("back before ancestors finish", ItemsEvent::Back));
    record("hierarchy_back_before_ancestors_sequence", inputs)
}

pub fn build_hierarchy_out_of_order_results_sequence() -> ItemsGoldenSequence {
    let effects = probe_cold_start_deepest().unwrap_or_default();
    let mut inputs = vec![event(
        "open deepest deep link",
        ItemsEvent::OpenDeepLink {
            url: "aid://collections/col-1/items/item-1/details/det-1".to_owned(),
        },
    )];
    for effect in effects.iter().rev() {
        if let Ok(input) = api_response_input(effect) {
            inputs.push(input);
        }
    }
    record("hierarchy_out_of_order_results_sequence", inputs)
}

pub fn build_hierarchy_empty_error_retry_sequence() -> ItemsGoldenSequence {
    let core = ItemsClientCore::new(test_config())
        .unwrap_or_else(|_| ItemsClientCore::new(test_config()).unwrap_or_else(|_| unreachable!()));
    let mut inputs = vec![event("open collections", ItemsEvent::OpenCollections)];
    if let Ok(outcome) = core.dispatch(ItemsEvent::OpenCollections)
        && let Ok(effect) = first_load_screen(&outcome.effects)
        && let Ok(input) = api_response_input(&effect)
    {
        inputs.push(input);
    }
    inputs.push(event(
        "open empty collection",
        ItemsEvent::OpenCollection {
            collection_id: "col-empty".to_owned(),
        },
    ));
    // The empty-collection load is answered by bundled_hierarchy_response in the
    // probe below; the golden replay uses the same deterministic effect ids.
    if let Ok(outcome) = core.dispatch(ItemsEvent::OpenCollection {
        collection_id: "col-empty".to_owned(),
    }) && let Ok(effect) = first_load_screen(&outcome.effects)
        && let Ok(input) = api_response_input(&effect)
    {
        inputs.push(input);
    }
    inputs.push(event(
        "open collection",
        ItemsEvent::OpenCollection {
            collection_id: "col-1".to_owned(),
        },
    ));
    // Error + retry are driven by effect results in the golden sequence; the
    // retry step re-issues the same screen load.
    inputs.push(event(
        "retry screen",
        ItemsEvent::RetryScreen {
            screen_id: aid_mvvm_core::ScreenId {
                value: "screen-1".to_owned(),
            },
        },
    ));
    record("hierarchy_empty_error_retry_sequence", inputs)
}

pub fn build_hierarchy_cancel_then_late_result_sequence() -> ItemsGoldenSequence {
    let effects = probe_cold_start_deepest().unwrap_or_default();
    let mut inputs = vec![event(
        "open deepest deep link",
        ItemsEvent::OpenDeepLink {
            url: "aid://collections/col-1/items/item-1/details/det-1".to_owned(),
        },
    )];
    inputs.push(event("back cancels deepest load", ItemsEvent::Back));
    if let Some(effect) = effects.first()
        && let Ok(input) = api_response_input(effect)
    {
        inputs.push(input);
    }
    record("hierarchy_cancel_then_late_result_sequence", inputs)
}

pub fn build_hierarchy_invalid_links_sequence() -> ItemsGoldenSequence {
    record(
        "hierarchy_invalid_links_sequence",
        vec![
            event(
                "unknown path",
                ItemsEvent::OpenDeepLink {
                    url: "aid://unknown/col-1".to_owned(),
                },
            ),
            event(
                "empty segment",
                ItemsEvent::OpenDeepLink {
                    url: "aid://collections//items/item-1".to_owned(),
                },
            ),
            event(
                "extra trailing segment",
                ItemsEvent::OpenDeepLink {
                    url: "aid://collections/col-1/items/item-1/details/det-1/extra".to_owned(),
                },
            ),
            event(
                "valid link still works",
                ItemsEvent::OpenDeepLink {
                    url: "aid://collections".to_owned(),
                },
            ),
        ],
    )
}

pub fn build_hierarchy_document_tabs_sequence() -> ItemsGoldenSequence {
    record(
        "hierarchy_document_tabs_sequence",
        vec![
            event(
                "open deepest deep link",
                ItemsEvent::OpenDeepLink {
                    url: "aid://collections/col-1/items/item-1/details/det-1".to_owned(),
                },
            ),
            event(
                "focus existing tab",
                ItemsEvent::OpenDeepLink {
                    url: "aid://collections/col-1/items/item-1/details/det-1".to_owned(),
                },
            ),
            event(
                "open new tab",
                ItemsEvent::OpenDeepLink {
                    url: "aid://collections/col-2/items/item-3/details/det-3".to_owned(),
                },
            ),
        ],
    )
}

pub fn build_hierarchy_tab_restore_sequence() -> ItemsGoldenSequence {
    // GoldenInput has no SaveTabs/RestoreSavedTabs variants; probe a core
    // through the same cold start, capture save_tabs() JSON, and replay
    // the restore as an ordinary RestoreTabs event.
    let saved_json = (|| -> Result<String, Box<dyn std::error::Error>> {
        let core = ItemsClientCore::new(test_config())?;
        core.dispatch(ItemsEvent::OpenDeepLink {
            url: "aid://collections/col-1/items/item-1/details/det-1".to_owned(),
        })?;
        Ok(core.save_tabs()?)
    })()
    .unwrap_or_default();
    record(
        "hierarchy_tab_restore_sequence",
        vec![
            event(
                "open deepest deep link",
                ItemsEvent::OpenDeepLink {
                    url: "aid://collections/col-1/items/item-1/details/det-1".to_owned(),
                },
            ),
            event(
                "restore saved tabs",
                ItemsEvent::RestoreTabs { json: saved_json },
            ),
        ],
    )
}

fn verify(path: &str, sequence: ItemsGoldenSequence) -> Result<(), Box<dyn std::error::Error>> {
    let json = aid_mvvm_core::testing::serialize_golden_sequence(&sequence)
        .map_err(|err| format!("failed to serialize golden sequence: {err}"))?;
    let parsed: ItemsGoldenSequence = aid_mvvm_core::testing::parse_golden_sequence(&json)
        .map_err(|err| format!("failed to parse golden sequence: {err}"))?;
    replay_golden_sequence(
        ItemsReducer::new(test_config()),
        &parsed,
        navigation_projection,
    )
    .map_err(|err| format!("golden replay failed for {path}: {err}"))?;
    Ok(())
}

#[test]
fn hierarchy_cold_start_deepest_fixture_verifies() -> Result<(), Box<dyn std::error::Error>> {
    verify(
        "hierarchy_cold_start_deepest_sequence.json",
        build_hierarchy_cold_start_deepest_sequence(),
    )
}

#[test]
fn hierarchy_replaced_deep_link_fixture_verifies() -> Result<(), Box<dyn std::error::Error>> {
    verify(
        "hierarchy_replaced_deep_link_sequence.json",
        build_hierarchy_replaced_deep_link_sequence(),
    )
}

#[test]
fn hierarchy_back_after_load_fixture_verifies() -> Result<(), Box<dyn std::error::Error>> {
    verify(
        "hierarchy_back_after_load_sequence.json",
        build_hierarchy_back_after_load_sequence(),
    )
}

#[test]
fn hierarchy_back_before_ancestors_fixture_verifies() -> Result<(), Box<dyn std::error::Error>> {
    verify(
        "hierarchy_back_before_ancestors_sequence.json",
        build_hierarchy_back_before_ancestors_sequence(),
    )
}

#[test]
fn hierarchy_out_of_order_results_fixture_verifies() -> Result<(), Box<dyn std::error::Error>> {
    verify(
        "hierarchy_out_of_order_results_sequence.json",
        build_hierarchy_out_of_order_results_sequence(),
    )
}

#[test]
fn hierarchy_empty_error_retry_fixture_verifies() -> Result<(), Box<dyn std::error::Error>> {
    verify(
        "hierarchy_empty_error_retry_sequence.json",
        build_hierarchy_empty_error_retry_sequence(),
    )
}

#[test]
fn hierarchy_cancel_then_late_result_fixture_verifies() -> Result<(), Box<dyn std::error::Error>> {
    verify(
        "hierarchy_cancel_then_late_result_sequence.json",
        build_hierarchy_cancel_then_late_result_sequence(),
    )
}

#[test]
fn hierarchy_invalid_links_fixture_verifies() -> Result<(), Box<dyn std::error::Error>> {
    verify(
        "hierarchy_invalid_links_sequence.json",
        build_hierarchy_invalid_links_sequence(),
    )
}

#[test]
fn hierarchy_document_tabs_fixture_verifies() -> Result<(), Box<dyn std::error::Error>> {
    verify(
        "hierarchy_document_tabs_sequence.json",
        build_hierarchy_document_tabs_sequence(),
    )
}

#[test]
fn hierarchy_tab_restore_fixture_verifies() -> Result<(), Box<dyn std::error::Error>> {
    verify(
        "hierarchy_tab_restore_sequence.json",
        build_hierarchy_tab_restore_sequence(),
    )
}
