use aid_mvvm_core::{ApiResponse, CoreError, EffectId};
use aid_mvvm_router::{RouterError, TabId};

use sample_client_core::config::SampleConfig;
use sample_client_core::features::items::{
    ItemDetail, ItemDetailStatus, ItemSummary, ItemsClientCore, ItemsEffect, ItemsError,
    ItemsEvent, ItemsListStatus, ItemsRoute,
};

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

fn api_response(id: &str, status: u16, body: &[u8]) -> ApiResponse {
    ApiResponse {
        effect_id: effect_id(id),
        status,
        headers: Vec::new(),
        body: body.to_vec(),
    }
}

fn assert_list_loaded(
    state: &sample_client_core::features::items::ItemsState,
    ids: &[&str],
) -> Result<(), Box<dyn std::error::Error>> {
    match &state.list {
        ItemsListStatus::Loaded { items } => {
            assert_eq!(items.len(), ids.len());
            for (item, id) in items.iter().zip(ids.iter()) {
                assert_eq!(&item.id, id);
            }
            Ok(())
        }
        other => Err(format!("expected Loaded, got {other:?}").into()),
    }
}

#[test]
fn full_list_empty_reload_loaded_detail_then_select_home() -> Result<(), Box<dyn std::error::Error>>
{
    let core = ItemsClientCore::new(test_config())?;
    let outcome = core.dispatch(ItemsEvent::LoadList)?;
    assert_eq!(outcome.effects.len(), 1);
    assert!(matches!(&outcome.effects[0], ItemsEffect::FetchList { .. }));
    assert_eq!(outcome.snapshot.state.list, ItemsListStatus::Loading);

    let outcome = core.submit_effect_result(
        &effect_id("fetch-items-list-1"),
        ItemsEvent::ListLoaded { items: Vec::new() },
    )?;
    assert_eq!(outcome.snapshot.state.list, ItemsListStatus::Empty);

    let outcome = core.dispatch(ItemsEvent::LoadList)?;
    assert_eq!(outcome.effects.len(), 1);
    let outcome = core.submit_effect_result(
        &effect_id("fetch-items-list-2"),
        ItemsEvent::ListLoaded {
            items: vec![summary("item-1"), summary("item-2")],
        },
    )?;
    assert_list_loaded(&outcome.snapshot.state, &["item-1", "item-2"])?;

    let outcome = core.dispatch(ItemsEvent::OpenItem {
        item_id: "item-1".to_owned(),
    })?;
    assert!(matches!(
        &outcome.effects[0],
        ItemsEffect::FetchDetail { item_id, .. } if item_id == "item-1"
    ));
    assert_eq!(
        outcome.snapshot.state.navigation.current_route,
        ItemsRoute::Detail {
            item_id: "item-1".to_owned()
        }
    );

    let outcome = core.submit_effect_result(
        &effect_id("fetch-item-detail-3"),
        ItemsEvent::DetailLoaded {
            item: detail("item-1"),
        },
    )?;
    assert_eq!(
        outcome.snapshot.state.detail,
        ItemDetailStatus::Loaded {
            item: detail("item-1")
        }
    );

    match core.dispatch(ItemsEvent::Back) {
        Err(ItemsError::Router {
            source: RouterError::CannotPopRoot,
        }) => {}
        other => {
            return Err(
                format!("expected CannotPopRoot on Back from detail tab, got {other:?}").into(),
            );
        }
    }

    let outcome = core.dispatch(ItemsEvent::SelectTab {
        tab_id: TabId {
            value: "home".to_owned(),
        },
    })?;
    assert_eq!(
        outcome.snapshot.state.navigation.current_route,
        ItemsRoute::List
    );
    Ok(())
}

#[test]
fn error_states_and_empty_item_id() -> Result<(), Box<dyn std::error::Error>> {
    let core = ItemsClientCore::new(test_config())?;
    let _ = core.dispatch(ItemsEvent::LoadList)?;
    let outcome = core.submit_effect_result(
        &effect_id("fetch-items-list-1"),
        ItemsEvent::ListLoadFailed {
            message: "list failed".to_owned(),
        },
    )?;
    assert_eq!(
        outcome.snapshot.state.list,
        ItemsListStatus::Error {
            message: "list failed".to_owned()
        }
    );

    let _ = core.dispatch(ItemsEvent::OpenItem {
        item_id: "item-1".to_owned(),
    })?;
    let outcome = core.submit_effect_result(
        &effect_id("fetch-item-detail-2"),
        ItemsEvent::DetailLoadFailed {
            item_id: "item-1".to_owned(),
            message: "detail failed".to_owned(),
        },
    )?;
    assert_eq!(
        outcome.snapshot.state.detail,
        ItemDetailStatus::Error {
            item_id: "item-1".to_owned(),
            message: "detail failed".to_owned()
        }
    );

    match core.dispatch(ItemsEvent::OpenItem {
        item_id: "  ".to_owned(),
    }) {
        Err(ItemsError::EmptyItemId) => Ok(()),
        other => Err(format!("expected EmptyItemId, got {other:?}").into()),
    }
}

#[test]
fn api_style_load_parses_responses_and_rejects_bad_responses()
-> Result<(), Box<dyn std::error::Error>> {
    let core = ItemsClientCore::new(test_config())?;
    let outcome = core.dispatch(ItemsEvent::LoadList)?;
    let Some(ItemsEffect::FetchList { request, .. }) = outcome.effects.first() else {
        return Err("expected FetchList effect".into());
    };
    assert_eq!(request.path, "/items?limit=10");
    let list_id = request.effect_id.clone();
    let outcome = core.submit_api_response(
        &list_id,
        api_response(
            &list_id.value,
            200,
            br#"[{"id":"item-1","title":"Title item-1","subtitle":"Subtitle item-1"}]"#,
        ),
    )?;
    assert_list_loaded(&outcome.snapshot.state, &["item-1"])?;

    let outcome = core.dispatch(ItemsEvent::OpenItem {
        item_id: "item-1".to_owned(),
    })?;
    let Some(ItemsEffect::FetchDetail { request, .. }) = outcome.effects.first() else {
        return Err("expected FetchDetail effect".into());
    };
    assert_eq!(request.path, "/items/item-1");
    let detail_id = request.effect_id.clone();
    let outcome = core.submit_api_response(
        &detail_id,
        api_response(
            &detail_id.value,
            200,
            br#"{"id":"item-1","title":"Title item-1","subtitle":"Subtitle item-1","body":"Body item-1"}"#,
        ),
    )?;
    assert_eq!(
        outcome.snapshot.state.detail,
        ItemDetailStatus::Loaded {
            item: detail("item-1")
        }
    );

    let core = ItemsClientCore::new(test_config())?;
    let _ = core.dispatch(ItemsEvent::LoadList)?;
    match core.submit_api_response(
        &effect_id("fetch-items-list-1"),
        api_response("fetch-items-list-1", 500, b"[]"),
    ) {
        Err(ItemsError::Core {
            source: CoreError::ResponseParseFailed { .. },
        }) => {}
        other => return Err(format!("expected ResponseParseFailed, got {other:?}").into()),
    }
    match core.submit_api_response(
        &effect_id("fetch-items-list-1"),
        api_response("fetch-items-list-1", 200, b"not json"),
    ) {
        Err(ItemsError::Core {
            source: CoreError::ResponseParseFailed { .. },
        }) => {}
        other => return Err(format!("expected ResponseParseFailed, got {other:?}").into()),
    }
    Ok(())
}

#[test]
fn deep_link_then_select_home_tab() -> Result<(), Box<dyn std::error::Error>> {
    let core = ItemsClientCore::new(test_config())?;
    let outcome = core.dispatch(ItemsEvent::OpenDeepLink {
        url: "aid://items/detail?id=item-2".to_owned(),
    })?;
    assert_eq!(
        outcome.snapshot.state.navigation.current_route,
        ItemsRoute::Detail {
            item_id: "item-2".to_owned()
        }
    );
    assert!(matches!(
        &outcome.effects[0],
        ItemsEffect::FetchDetail { item_id, .. } if item_id == "item-2"
    ));
    match core.dispatch(ItemsEvent::Back) {
        Err(ItemsError::Router {
            source: RouterError::CannotPopRoot,
        }) => {}
        other => {
            return Err(
                format!("expected CannotPopRoot on Back from detail tab, got {other:?}").into(),
            );
        }
    }

    let outcome = core.dispatch(ItemsEvent::SelectTab {
        tab_id: TabId {
            value: "home".to_owned(),
        },
    })?;
    assert_eq!(
        outcome.snapshot.state.navigation.current_route,
        ItemsRoute::List
    );
    Ok(())
}

#[test]
fn stale_effect_results_are_ignored() -> Result<(), Box<dyn std::error::Error>> {
    let core = ItemsClientCore::new(test_config())?;
    let _ = core.dispatch(ItemsEvent::LoadList)?;
    let before = core.snapshot();
    let outcome = core.submit_effect_result(
        &effect_id("unknown-999"),
        ItemsEvent::ListLoaded { items: Vec::new() },
    )?;
    assert!(outcome.ignored);
    assert_eq!(outcome.snapshot.state, before.state);

    let outcome = core.submit_effect_result(
        &effect_id("fetch-items-list-1"),
        ItemsEvent::ListLoaded { items: Vec::new() },
    )?;
    assert!(!outcome.ignored);
    let outcome = core.submit_effect_result(
        &effect_id("fetch-items-list-1"),
        ItemsEvent::ListLoaded { items: Vec::new() },
    )?;
    assert!(outcome.ignored);

    let outcome = core.submit_api_response(
        &effect_id("fetch-items-list-1"),
        api_response("some-other-id", 200, b"[]"),
    )?;
    assert!(outcome.ignored);
    Ok(())
}

#[test]
fn close_cancels_outstanding_effects_and_ignores_late_results()
-> Result<(), Box<dyn std::error::Error>> {
    let core = ItemsClientCore::new(test_config())?;
    let _ = core.dispatch(ItemsEvent::LoadList)?;
    let _ = core.dispatch(ItemsEvent::OpenItem {
        item_id: "item-1".to_owned(),
    })?;
    let cancelled = core.close();
    assert_eq!(cancelled.len(), 2);
    assert!(core.snapshot().closed);
    let outcome = core.submit_effect_result(
        &effect_id("fetch-items-list-1"),
        ItemsEvent::ListLoaded { items: Vec::new() },
    )?;
    assert!(outcome.ignored);
    assert!(outcome.snapshot.closed);
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
mod uniffi_facade {
    use std::sync::{Arc, Mutex};

    use aid_mvvm_core::{ApiResponse, EffectId, HasEffectId};
    use sample_client_core::bindings::uniffi_facade::{ItemsApp, ItemsStateObserver};
    use sample_client_core::config::SampleConfig;
    use sample_client_core::features::items::{ItemDetail, ItemsEvent, ItemsSnapshot, ItemsState};

    struct RecordingObserver {
        snapshots: Arc<Mutex<Vec<ItemsSnapshot>>>,
    }

    impl ItemsStateObserver for RecordingObserver {
        fn on_snapshot(&self, snapshot: ItemsSnapshot) {
            if let Ok(mut guard) = self.snapshots.lock() {
                guard.push(snapshot);
            }
        }
    }

    fn config() -> SampleConfig {
        SampleConfig {
            api_base_url: "https://example.test".to_owned(),
            environment: "test".to_owned(),
            max_items: 10,
        }
    }

    #[test]
    fn uniffi_items_app_notifies_dispatches_and_closes() -> Result<(), Box<dyn std::error::Error>> {
        let app = ItemsApp::new(config())?;
        let snapshots: Arc<Mutex<Vec<ItemsSnapshot>>> = Arc::new(Mutex::new(Vec::new()));
        let observer = RecordingObserver {
            snapshots: Arc::clone(&snapshots),
        };
        let _observer_id = app.add_observer(Box::new(observer));
        let outcome = app.dispatch(ItemsEvent::LoadList)?;
        assert_eq!(outcome.effects.len(), 1);
        let Some(effect) = outcome.effects.first() else {
            return Err("expected effect".into());
        };
        let effect_id = effect.effect_id().clone();
        let response = ApiResponse {
            effect_id: effect_id.clone(),
            status: 200,
            headers: Vec::new(),
            body: br#"[{"id":"item-1","title":"Title item-1","subtitle":"Subtitle item-1"}]"#
                .to_vec(),
        };
        let outcome = app.submit_api_response(effect_id, response)?;
        assert!(!outcome.ignored);
        let cancelled = app.close();
        assert_eq!(cancelled.len(), 0);
        assert!(app.snapshot().closed);
        let guard = snapshots.lock().map_err(|_| "observer lock poisoned")?;
        assert!(!guard.is_empty());
        let _ = ItemDetail {
            id: "item-1".to_owned(),
            title: "Title item-1".to_owned(),
            subtitle: "Subtitle item-1".to_owned(),
            body: "Body item-1".to_owned(),
        };
        let _ = ItemsState {
            list: sample_client_core::features::items::ItemsListStatus::Idle,
            detail: sample_client_core::features::items::ItemDetailStatus::Idle,
            active_list_effect_id: None,
            active_detail_effect_id: None,
            navigation: app.navigation_state(),
            tabs: sample_client_core::features::items::initial_tab_workspace(),
            screen_entries: Vec::new(),
            transition_gallery_requested: None,
        };
        let _ = EffectId {
            value: "unused".to_owned(),
        };
        Ok(())
    }
}
