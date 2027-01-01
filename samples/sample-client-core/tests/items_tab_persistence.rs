//! Tests for items tab workspace persistence and cancellation on close.

use aid_mvvm_core::{EffectId, HasEffectId};
use sample_client_core::config::SampleConfig;
use sample_client_core::features::items::{ItemDetail, ItemsClientCore, ItemsEvent, item_tab_id};

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn new_core() -> Result<ItemsClientCore, Box<dyn std::error::Error>> {
    Ok(ItemsClientCore::new(SampleConfig {
        api_base_url: "https://example.test".to_owned(),
        environment: "test".to_owned(),
        max_items: 10,
    })?)
}

fn open_item(
    core: &ItemsClientCore,
    item_id: &str,
) -> Result<EffectId, Box<dyn std::error::Error>> {
    let outcome = core.dispatch(ItemsEvent::OpenItem {
        item_id: item_id.to_owned(),
    })?;
    let Some(effect) = outcome.effects.first() else {
        return Err("expected at least one effect when opening an item".into());
    };
    Ok(effect.effect_id().clone())
}

#[test]
fn save_and_restore_round_trip_into_new_app() -> TestResult {
    let source = new_core()?;
    open_item(&source, "42")?;
    let json = source.save_tabs()?;
    let restored = new_core()?;
    let outcome = restored.dispatch(ItemsEvent::RestoreTabs { json })?;
    let snapshot = restored.snapshot();
    assert_eq!(snapshot.state.tabs.tabs.len(), 2);
    let Some(first_tab) = snapshot.state.tabs.tabs.first() else {
        return Err("expected a first tab after restore".into());
    };
    assert_eq!(first_tab.id.value, "home");
    assert!(!outcome.effects.is_empty());
    let Some(first_effect) = outcome.effects.first() else {
        return Err("expected at least one effect after restore".into());
    };
    let Some(second_tab) = snapshot.state.tabs.tabs.get(1) else {
        return Err("expected a second tab after restore".into());
    };
    assert!(
        second_tab
            .outstanding_effects
            .contains(&first_effect.effect_id().clone())
    );
    Ok(())
}

#[test]
fn restore_invalid_json_leaves_state_unchanged() -> TestResult {
    let core = new_core()?;
    let before = core.snapshot();
    assert!(
        core.dispatch(ItemsEvent::RestoreTabs {
            json: "not json".to_owned(),
        })
        .is_err()
    );
    assert_eq!(core.snapshot(), before);
    Ok(())
}

#[test]
fn restore_missing_home_tab_leaves_state_unchanged() -> TestResult {
    let core = new_core()?;
    let before = core.snapshot();
    assert!(
        core.dispatch(ItemsEvent::RestoreTabs {
            json: r#"{"tabs":[],"active_tab":null}"#.to_owned(),
        })
        .is_err()
    );
    assert_eq!(core.snapshot(), before);
    Ok(())
}

#[test]
fn closing_tab_with_pending_detail_cancels_effect() -> TestResult {
    let core = new_core()?;
    let effect_id = open_item(&core, "42")?;
    let outcome = core.dispatch(ItemsEvent::CloseTab {
        tab_id: item_tab_id("42")?,
    })?;
    assert!(
        outcome
            .cancelled_effects
            .iter()
            .any(|cancelled| cancelled.effect_id == effect_id)
    );
    assert_eq!(core.snapshot().state.tabs.tabs.len(), 1);
    Ok(())
}

#[test]
fn late_result_for_cancelled_effect_is_ignored() -> TestResult {
    let core = new_core()?;
    let effect_id = open_item(&core, "42")?;
    core.dispatch(ItemsEvent::CloseTab {
        tab_id: item_tab_id("42")?,
    })?;
    let outcome = core.submit_effect_result(
        &effect_id,
        ItemsEvent::DetailLoaded {
            item: ItemDetail {
                id: "42".to_owned(),
                title: "Item 42".to_owned(),
                subtitle: "subtitle".to_owned(),
                body: "body".to_owned(),
            },
        },
    )?;
    assert!(outcome.ignored);
    assert!(outcome.effects.is_empty());
    Ok(())
}

#[test]
fn opening_second_item_does_not_cancel_first_pending_load() -> TestResult {
    let core = new_core()?;
    let first_effect_id = open_item(&core, "42")?;
    let second_outcome = core.dispatch(ItemsEvent::OpenItem {
        item_id: "43".to_owned(),
    })?;
    assert!(second_outcome.cancelled_effects.is_empty());
    assert!(
        !second_outcome
            .cancelled_effects
            .iter()
            .any(|cancelled| cancelled.effect_id == first_effect_id)
    );
    let outcome = core.submit_effect_result(
        &first_effect_id,
        ItemsEvent::DetailLoaded {
            item: ItemDetail {
                id: "42".to_owned(),
                title: "Item 42".to_owned(),
                subtitle: "subtitle".to_owned(),
                body: "body".to_owned(),
            },
        },
    )?;
    assert!(!outcome.ignored);
    assert_eq!(core.snapshot().state.tabs.tabs.len(), 3);
    Ok(())
}

#[test]
fn closing_other_tabs_cancels_pending_loads_of_removed_tabs() -> TestResult {
    let core = new_core()?;
    let kept_effect_id = open_item(&core, "42")?;
    let removed_effect_id = open_item(&core, "43")?;
    let outcome = core.dispatch(ItemsEvent::CloseOtherTabs {
        tab_id: item_tab_id("42")?,
    })?;
    assert!(
        outcome
            .cancelled_effects
            .iter()
            .any(|cancelled| cancelled.effect_id == removed_effect_id)
    );
    assert!(
        !outcome
            .cancelled_effects
            .iter()
            .any(|cancelled| cancelled.effect_id == kept_effect_id)
    );
    assert_eq!(core.snapshot().state.tabs.tabs.len(), 2);
    let late = core.submit_effect_result(
        &removed_effect_id,
        ItemsEvent::DetailLoaded {
            item: ItemDetail {
                id: "43".to_owned(),
                title: "Item 43".to_owned(),
                subtitle: "subtitle".to_owned(),
                body: "body".to_owned(),
            },
        },
    )?;
    assert!(late.ignored);
    Ok(())
}
