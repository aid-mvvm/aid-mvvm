//! Behavior tests for the generic sample client core.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread;

use aid_mvvm_core::{ApiMethod, ApiResponse, EffectId, Observer, Snapshot};
use sample_client_core::config::SampleConfig;
use sample_client_core::engine::SampleClientCore;
use sample_client_core::types::{
    AppNavigationAction, CatalogItem, SampleEffect, SampleError, SampleEvent, SampleRoute,
    SampleState,
};

fn config() -> SampleConfig {
    SampleConfig {
        api_base_url: "https://example.invalid".to_owned(),
        environment: "test".to_owned(),
        max_items: 2,
    }
}

fn item(id: &str) -> CatalogItem {
    CatalogItem {
        id: id.to_owned(),
        title: format!("Item {id}"),
        completed: false,
    }
}

fn core() -> Result<SampleClientCore, Box<dyn std::error::Error>> {
    Ok(SampleClientCore::new(config())?)
}

#[test]
fn invalid_config_is_rejected() -> Result<(), Box<dyn std::error::Error>> {
    let mut bad = config();
    bad.api_base_url = "ftp://example.invalid".to_owned();
    assert!(matches!(
        SampleClientCore::new(bad),
        Err(SampleError::InvalidConfig { .. })
    ));
    let mut bad = config();
    bad.max_items = 0;
    assert!(matches!(
        SampleClientCore::new(bad),
        Err(SampleError::InvalidConfig { .. })
    ));
    Ok(())
}

#[test]
fn valid_config_and_initial_state() -> Result<(), Box<dyn std::error::Error>> {
    let core = core()?;
    assert_eq!(core.config(), config());
    let snapshot = core.snapshot();
    assert_eq!(snapshot.revision, 0);
    assert_eq!(snapshot.state.environment, "test");
    assert_eq!(snapshot.state.navigation.current_route, SampleRoute::Home);
    Ok(())
}

#[test]
fn load_items_emits_fetch_effect_with_request() -> Result<(), Box<dyn std::error::Error>> {
    let core = core()?;
    let outcome = core.dispatch(SampleEvent::LoadItems)?;
    assert!(outcome.snapshot.state.loading);
    assert_eq!(outcome.effects.len(), 1);
    let SampleEffect::FetchItems { request, .. } = &outcome.effects[0] else {
        return Err("expected FetchItems effect".into());
    };
    assert_eq!(request.method, ApiMethod::Get);
    assert!(request.path.starts_with("/items?limit="));
    assert!(
        request
            .headers
            .iter()
            .any(|h| h.name == "accept" && h.value == "application/json")
    );
    Ok(())
}

#[test]
fn items_loaded_truncates_to_max_items() -> Result<(), Box<dyn std::error::Error>> {
    let core = core()?;
    let outcome = core.dispatch(SampleEvent::ItemsLoaded {
        items: vec![item("1"), item("2"), item("3")],
    })?;
    assert_eq!(outcome.snapshot.state.items.len(), 2);
    assert!(!outcome.snapshot.state.loading);
    Ok(())
}

#[test]
fn select_item_rejects_empty_and_unknown_ids() -> Result<(), Box<dyn std::error::Error>> {
    let core = core()?;
    core.dispatch(SampleEvent::ItemsLoaded {
        items: vec![item("1")],
    })?;
    assert!(matches!(
        core.dispatch(SampleEvent::SelectItem {
            item_id: " ".to_owned()
        }),
        Err(SampleError::EmptyItemId)
    ));
    assert!(matches!(
        core.dispatch(SampleEvent::SelectItem {
            item_id: "missing".to_owned()
        }),
        Err(SampleError::ItemNotFound { .. })
    ));
    let outcome = core.dispatch(SampleEvent::SelectItem {
        item_id: "1".to_owned(),
    })?;
    assert_eq!(
        outcome.snapshot.state.selected_item_id.as_deref(),
        Some("1")
    );
    assert_eq!(outcome.effects.len(), 1);
    Ok(())
}

#[test]
fn navigation_push_pop_modal_and_reset() -> Result<(), Box<dyn std::error::Error>> {
    let core = core()?;
    core.dispatch(SampleEvent::Navigate {
        action: AppNavigationAction::Push {
            route: SampleRoute::Settings,
        },
    })?;
    assert_eq!(
        core.snapshot().state.navigation.current_route,
        SampleRoute::Settings
    );
    core.dispatch(SampleEvent::Navigate {
        action: AppNavigationAction::PresentModal {
            route: SampleRoute::HelpModal,
            presentation: aid_mvvm_router::ModalPresentation::Sheet,
        },
    })?;
    assert_eq!(core.snapshot().state.navigation.modals.len(), 1);
    core.dispatch(SampleEvent::Navigate {
        action: AppNavigationAction::DismissModal,
    })?;
    assert!(core.snapshot().state.navigation.modals.is_empty());
    core.dispatch(SampleEvent::Navigate {
        action: AppNavigationAction::Pop,
    })?;
    assert_eq!(
        core.snapshot().state.navigation.current_route,
        SampleRoute::Home
    );
    core.dispatch(SampleEvent::Navigate {
        action: AppNavigationAction::Reset {
            root: SampleRoute::Settings,
        },
    })?;
    assert_eq!(
        core.snapshot().state.navigation.current_route,
        SampleRoute::Settings
    );
    Ok(())
}

#[test]
fn deep_link_success_and_errors() -> Result<(), Box<dyn std::error::Error>> {
    let core = core()?;
    core.dispatch(SampleEvent::OpenDeepLink {
        url: "https://example.com/items/detail?id=42".to_owned(),
    })?;
    assert_eq!(
        core.snapshot().state.navigation.current_route,
        SampleRoute::ItemDetail {
            item_id: "42".to_owned()
        }
    );
    assert!(matches!(
        core.dispatch(SampleEvent::OpenDeepLink {
            url: "not a link".to_owned()
        }),
        Err(SampleError::DeepLink { .. })
    ));
    assert!(matches!(
        core.dispatch(SampleEvent::OpenDeepLink {
            url: "/unknown".to_owned()
        }),
        Err(SampleError::DeepLink { .. })
    ));
    Ok(())
}

#[test]
fn fail_with_returns_domain_error() -> Result<(), Box<dyn std::error::Error>> {
    let core = core()?;
    assert!(matches!(
        core.dispatch(SampleEvent::FailWith {
            message: "boom".to_owned()
        }),
        Err(SampleError::Domain { .. })
    ));
    Ok(())
}

#[test]
fn effect_result_and_api_response_and_stale_duplicate() -> Result<(), Box<dyn std::error::Error>> {
    let core = core()?;
    let outcome = core.dispatch(SampleEvent::LoadItems)?;
    let SampleEffect::FetchItems { effect_id, .. } = &outcome.effects[0] else {
        return Err("expected FetchItems".into());
    };
    let effect_id = effect_id.clone();
    let response = ApiResponse {
        effect_id: effect_id.clone(),
        status: 200,
        headers: Vec::new(),
        body: serde_json::to_vec(&vec![item("1")])?,
    };
    let outcome = core.submit_api_response(&effect_id, response)?;
    assert_eq!(outcome.snapshot.state.items.len(), 1);
    // Duplicate result for the same effect id is ignored.
    let outcome = core.submit_effect_result(
        &effect_id,
        SampleEvent::ItemsLoaded {
            items: vec![item("9")],
        },
    )?;
    assert!(outcome.ignored);
    assert_eq!(core.snapshot().state.items[0].id, "1");
    Ok(())
}

#[test]
fn non_success_api_response_returns_core_error() -> Result<(), Box<dyn std::error::Error>> {
    let core = core()?;
    let outcome = core.dispatch(SampleEvent::LoadItems)?;
    let SampleEffect::FetchItems { effect_id, .. } = &outcome.effects[0] else {
        return Err("expected FetchItems".into());
    };
    let response = ApiResponse {
        effect_id: effect_id.clone(),
        status: 500,
        headers: Vec::new(),
        body: Vec::new(),
    };
    assert!(matches!(
        core.submit_api_response(effect_id, response),
        Err(SampleError::Core { .. })
    ));
    Ok(())
}

struct RecordingObserver {
    seen: Arc<Mutex<Vec<u32>>>,
}

impl Observer<SampleState> for RecordingObserver {
    fn on_snapshot(&self, snapshot: &Snapshot<SampleState>) {
        if let Ok(mut guard) = self.seen.lock() {
            guard.push(snapshot.revision);
        }
    }
}

#[test]
fn observer_registration_and_removal() -> Result<(), Box<dyn std::error::Error>> {
    let core = core()?;
    let seen = Arc::new(Mutex::new(Vec::new()));
    let id = core.add_observer(RecordingObserver {
        seen: Arc::clone(&seen),
    });
    core.dispatch(SampleEvent::ItemsLoaded {
        items: vec![item("1")],
    })?;
    assert!(core.remove_observer(id));
    assert!(!core.remove_observer(id));
    let count = seen.lock().map(|g| g.len()).unwrap_or(0);
    assert_eq!(count, 1);
    Ok(())
}

#[test]
fn close_cancels_active_effects() -> Result<(), Box<dyn std::error::Error>> {
    let core = core()?;
    core.dispatch(SampleEvent::LoadItems)?;
    assert_eq!(core.active_effect_ids().len(), 1);
    let cancelled = core.close();
    assert_eq!(cancelled.len(), 1);
    assert!(core.snapshot().closed);
    Ok(())
}

struct ReentrantObserver {
    core: Arc<SampleClientCore>,
    fired: Arc<AtomicBool>,
    nested: Arc<Mutex<Option<sample_client_core::types::AppDispatchOutcome>>>,
}

impl Observer<SampleState> for ReentrantObserver {
    fn on_snapshot(&self, _snapshot: &Snapshot<SampleState>) {
        if self.fired.swap(true, Ordering::SeqCst) {
            return;
        }
        if let Ok(outcome) = self.core.dispatch(SampleEvent::SelectItem {
            item_id: "2".to_owned(),
        }) && let Ok(mut guard) = self.nested.lock()
        {
            *guard = Some(outcome);
        }
    }
}

#[test]
fn stale_api_response_is_ignored() -> Result<(), Box<dyn std::error::Error>> {
    let core = core()?;
    let outcome = core.dispatch(SampleEvent::LoadItems)?;
    let SampleEffect::FetchItems { effect_id, .. } = &outcome.effects[0] else {
        return Err("expected FetchItems".into());
    };
    let effect_id = effect_id.clone();
    let make_response = |effect_id: &EffectId| -> Result<ApiResponse, Box<dyn std::error::Error>> {
        Ok(ApiResponse {
            effect_id: effect_id.clone(),
            status: 200,
            headers: Vec::new(),
            body: serde_json::to_vec(&vec![item("1")])?,
        })
    };
    let outcome = core.submit_api_response(&effect_id, make_response(&effect_id)?)?;
    assert!(!outcome.ignored);
    assert_eq!(outcome.snapshot.state.items.len(), 1);
    let outcome = core.submit_api_response(&effect_id, make_response(&effect_id)?)?;
    assert!(outcome.ignored);
    assert_eq!(core.snapshot().state.items.len(), 1);
    assert_eq!(core.snapshot().state.items[0].id, "1");
    Ok(())
}

#[test]
fn mismatched_api_response_effect_id_is_ignored() -> Result<(), Box<dyn std::error::Error>> {
    let core = core()?;
    let outcome = core.dispatch(SampleEvent::LoadItems)?;
    let SampleEffect::FetchItems { effect_id, .. } = &outcome.effects[0] else {
        return Err("expected FetchItems".into());
    };
    let effect_id = effect_id.clone();
    let other = EffectId::new("mismatched")?;
    let response = ApiResponse {
        effect_id: effect_id.clone(),
        status: 200,
        headers: Vec::new(),
        body: serde_json::to_vec(&vec![item("1")])?,
    };
    let outcome = core.submit_api_response(&other, response)?;
    assert!(outcome.ignored);
    assert!(outcome.effects.is_empty());
    assert!(outcome.cancelled_effects.is_empty());
    assert!(!outcome.queued);
    assert!(outcome.later_errors.is_empty());
    assert!(core.snapshot().state.items.is_empty());
    assert!(core.snapshot().state.loading);
    Ok(())
}

struct BlockingObserver {
    entered: Mutex<Option<Sender<()>>>,
    release: Mutex<Option<Receiver<()>>>,
    fired: AtomicBool,
}

impl Observer<SampleState> for BlockingObserver {
    fn on_snapshot(&self, _snapshot: &Snapshot<SampleState>) {
        if self.fired.swap(true, Ordering::SeqCst) {
            return;
        }
        if let Some(tx) = self.entered.lock().ok().and_then(|mut g| g.take()) {
            let _ = tx.send(());
        }
        if let Some(rx) = self.release.lock().ok().and_then(|mut g| g.take()) {
            let _ = rx.recv();
        }
    }
}

#[test]
fn concurrent_dispatch_from_another_thread_is_queued_by_store()
-> Result<(), Box<dyn std::error::Error>> {
    let core = Arc::new(core()?);
    core.dispatch(SampleEvent::ItemsLoaded {
        items: vec![item("1"), item("2")],
    })?;
    let (entered_tx, entered_rx) = mpsc::channel();
    let (release_tx, release_rx) = mpsc::channel();
    core.add_observer(BlockingObserver {
        entered: Mutex::new(Some(entered_tx)),
        release: Mutex::new(Some(release_rx)),
        fired: AtomicBool::new(false),
    });
    let core_a = Arc::clone(&core);
    let handle_a = thread::spawn(move || {
        core_a.dispatch(SampleEvent::SelectItem {
            item_id: "1".to_owned(),
        })
    });
    entered_rx.recv()?;
    let core_b = Arc::clone(&core);
    let handle_b = thread::spawn(move || {
        core_b.dispatch(SampleEvent::SelectItem {
            item_id: "2".to_owned(),
        })
    });
    let outcome_b = handle_b.join().map_err(|_| "thread B panicked")??;
    assert!(outcome_b.effects.is_empty());
    assert!(!outcome_b.ignored);
    assert!(!outcome_b.queued);
    let _ = release_tx.send(());
    let outcome_a = handle_a.join().map_err(|_| "thread A panicked")??;
    assert!(!outcome_a.queued);
    assert_eq!(outcome_a.effects.len(), 2);
    assert_eq!(core.snapshot().state.selected_item_id.as_deref(), Some("2"));
    Ok(())
}

#[test]
fn reentrant_dispatch_is_queued_and_outer_receives_both_effects()
-> Result<(), Box<dyn std::error::Error>> {
    let core = Arc::new(core()?);
    core.dispatch(SampleEvent::ItemsLoaded {
        items: vec![item("1"), item("2")],
    })?;
    let nested = Arc::new(Mutex::new(None));
    core.add_observer(ReentrantObserver {
        core: Arc::clone(&core),
        fired: Arc::new(AtomicBool::new(false)),
        nested: Arc::clone(&nested),
    });
    let outer = core.dispatch(SampleEvent::SelectItem {
        item_id: "1".to_owned(),
    })?;
    let nested_outcome = nested.lock().ok().and_then(|g| g.clone());
    let Some(nested_outcome) = nested_outcome else {
        return Err("nested dispatch did not run".into());
    };
    assert!(nested_outcome.queued);
    assert!(nested_outcome.effects.is_empty());
    assert_eq!(outer.effects.len(), 2);
    assert!(!outer.queued);
    assert_eq!(outer.snapshot.state.selected_item_id.as_deref(), Some("2"));
    Ok(())
}
