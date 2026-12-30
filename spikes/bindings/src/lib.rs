pub mod types;

pub use types::{
    CoordinatorBoundaryBundle, CoreBoundaryBundle, Effect, Event, GuardBoundaryBundle, KeyValue,
    NavigationState, Route, RouterBoundaryBundle, Snapshot, SpikeError, TransitionOutcome,
};

#[cfg(target_arch = "wasm32")]
use wasm_bindgen::prelude::*;

#[cfg(not(target_arch = "wasm32"))]
use std::sync::Arc;
use std::sync::{Mutex, MutexGuard};

#[cfg(not(target_arch = "wasm32"))]
uniffi::setup_scaffolding!();

#[cfg(not(target_arch = "wasm32"))]
#[uniffi::export(callback_interface)]
pub trait StateObserver: Send + Sync {
    fn on_snapshot(&self, snapshot: Snapshot);
}

pub struct SpikeStore {
    snapshot: Mutex<Snapshot>,
    #[cfg(not(target_arch = "wasm32"))]
    observers: Mutex<Vec<Arc<dyn StateObserver>>>,
    #[cfg(target_arch = "wasm32")]
    observers: std::sync::Mutex<Vec<js_sys::Function>>,
}

impl SpikeStore {
    pub fn new_initial() -> Self {
        Self {
            snapshot: Mutex::new(Snapshot {
                revision: 0,
                selected_item_id: None,
                items: Vec::new(),
                navigation: NavigationState {
                    stack: vec![Route::Home],
                    modal: None,
                    active_tab: "home".to_owned(),
                },
            }),
            observers: Mutex::new(Vec::new()),
        }
    }

    fn lock_snapshot(&self) -> MutexGuard<'_, Snapshot> {
        match self.snapshot.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn lock_observers(&self) -> MutexGuard<'_, Vec<Arc<dyn StateObserver>>> {
        match self.observers.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        }
    }

    #[cfg(target_arch = "wasm32")]
    fn lock_observers(&self) -> MutexGuard<'_, Vec<js_sys::Function>> {
        match self.observers.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        }
    }

    pub fn current_snapshot(&self) -> Snapshot {
        self.lock_snapshot().clone()
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn add_observer(&self, observer: Box<dyn StateObserver>) {
        self.lock_observers().push(Arc::from(observer));
    }

    #[cfg(target_arch = "wasm32")]
    pub fn add_observer(&self, callback: js_sys::Function) {
        self.lock_observers().push(callback);
    }

    fn notify(&self, snapshot: &Snapshot) {
        // Copy the observer handles and release the lock before calling out.
        let observers = self.lock_observers().clone();
        #[cfg(not(target_arch = "wasm32"))]
        {
            for observer in observers {
                observer.on_snapshot(snapshot.clone());
            }
        }
        #[cfg(target_arch = "wasm32")]
        {
            if let Ok(value) = tsify::Ts::from_rust(snapshot) {
                let value = value.js_value();
                for callback in observers {
                    let _ = callback.call1(&wasm_bindgen::JsValue::NULL, &value);
                }
            }
        }
    }

    pub fn dispatch_event(&self, event: Event) -> Result<TransitionOutcome, SpikeError> {
        let (outcome, snapshot) = {
            let mut guard = self.lock_snapshot();
            match event {
                Event::SelectItem { id } => {
                    if id.trim().is_empty() {
                        return Err(SpikeError::EmptyItemId);
                    }
                    guard.revision = guard.revision.saturating_add(1);
                    guard.selected_item_id = Some(id.clone());
                    guard.navigation.stack.push(Route::ItemDetail {
                        id: id.clone(),
                        tab: None,
                    });
                    let outcome = TransitionOutcome {
                        snapshot: guard.clone(),
                        effects: vec![Effect::FetchItem {
                            effect_id: format!("fetch-{id}"),
                            url: format!("/items/{id}"),
                            headers: Vec::new(),
                        }],
                    };
                    (outcome, guard.clone())
                }
                Event::OpenSettings => {
                    guard.revision = guard.revision.saturating_add(1);
                    guard.navigation.modal = Some(Route::Settings);
                    let outcome = TransitionOutcome {
                        snapshot: guard.clone(),
                        effects: Vec::new(),
                    };
                    (outcome, guard.clone())
                }
                Event::GoBack => {
                    if guard.navigation.modal.is_some() {
                        guard.navigation.modal = None;
                    } else if guard.navigation.stack.len() <= 1 {
                        return Err(SpikeError::CannotPopRoot);
                    } else {
                        let _ = guard.navigation.stack.pop();
                    }
                    guard.revision = guard.revision.saturating_add(1);
                    let outcome = TransitionOutcome {
                        snapshot: guard.clone(),
                        effects: Vec::new(),
                    };
                    (outcome, guard.clone())
                }
                Event::EffectCompleted { effect_id, payload } => {
                    guard.revision = guard.revision.saturating_add(1);
                    guard.items.push(format!("{effect_id}:{payload}"));
                    let outcome = TransitionOutcome {
                        snapshot: guard.clone(),
                        effects: Vec::new(),
                    };
                    (outcome, guard.clone())
                }
            }
        };
        self.notify(&snapshot);
        Ok(outcome)
    }

    pub fn parse_route_path(path: &str) -> Result<Route, SpikeError> {
        match path {
            "/" => Ok(Route::Home),
            "/settings" => Ok(Route::Settings),
            _ => {
                if let Some(id) = path.strip_prefix("/items/") {
                    if !id.is_empty() && !id.contains('/') {
                        Ok(Route::ItemDetail {
                            id: id.to_owned(),
                            tab: None,
                        })
                    } else {
                        Err(SpikeError::UnknownRoute {
                            path: path.to_owned(),
                        })
                    }
                } else {
                    Err(SpikeError::UnknownRoute {
                        path: path.to_owned(),
                    })
                }
            }
        }
    }
}

impl Default for SpikeStore {
    fn default() -> Self {
        Self::new_initial()
    }
}

#[cfg(not(target_arch = "wasm32"))]
#[derive(uniffi::Object)]
pub struct SpikeApp {
    inner: SpikeStore,
}

#[cfg(not(target_arch = "wasm32"))]
impl Default for SpikeApp {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(not(target_arch = "wasm32"))]
#[uniffi::export]
impl SpikeApp {
    #[uniffi::constructor]
    pub fn new() -> Self {
        Self {
            inner: SpikeStore::new_initial(),
        }
    }

    pub fn snapshot(&self) -> Snapshot {
        self.inner.current_snapshot()
    }

    pub fn dispatch(&self, event: Event) -> Result<TransitionOutcome, SpikeError> {
        self.inner.dispatch_event(event)
    }

    pub fn add_observer(&self, observer: Box<dyn StateObserver>) {
        self.inner.add_observer(observer);
    }
}

#[cfg(not(target_arch = "wasm32"))]
#[uniffi::export]
pub fn parse_route(path: String) -> Result<Route, SpikeError> {
    SpikeStore::parse_route_path(&path)
}

#[cfg(not(target_arch = "wasm32"))]
#[uniffi::export]
pub fn echo_core_bundle(
    bundle: CoreBoundaryBundle,
) -> Result<CoreBoundaryBundle, aid_mvvm_core::CoreError> {
    if !bundle.effect_id.is_valid() {
        return Err(aid_mvvm_core::CoreError::EmptyEffectId);
    }
    Ok(bundle)
}

#[cfg(not(target_arch = "wasm32"))]
#[uniffi::export]
pub fn echo_router_bundle(
    bundle: RouterBoundaryBundle,
) -> Result<RouterBoundaryBundle, aid_mvvm_router::RouterError> {
    if !bundle.tab_id.is_valid() {
        return Err(aid_mvvm_router::RouterError::EmptyTabId);
    }
    bundle.param.validate()?;
    bundle.route.validate()?;
    Ok(bundle)
}

#[cfg(not(target_arch = "wasm32"))]
#[uniffi::export]
pub fn echo_guard_bundle(
    bundle: GuardBoundaryBundle,
) -> Result<GuardBoundaryBundle, aid_mvvm_router::GuardError> {
    if let aid_mvvm_router::GuardDecision::Deny { reason } = &bundle.decision {
        return Err(aid_mvvm_router::GuardError::Denied {
            reason: reason.clone(),
        });
    }
    Ok(bundle)
}

#[cfg(not(target_arch = "wasm32"))]
#[uniffi::export]
pub fn parse_deep_link_serialized_spike(
    link: String,
) -> Result<aid_mvvm_router::SerializedRoute, aid_mvvm_router::DeepLinkError> {
    aid_mvvm_router::parse_deep_link_to_serialized(&link)
}

#[cfg(not(target_arch = "wasm32"))]
#[uniffi::export]
pub fn echo_coordinator_bundle(
    bundle: CoordinatorBoundaryBundle,
) -> Result<CoordinatorBoundaryBundle, aid_mvvm_router::CoordinatorError> {
    if !bundle.id.is_valid() {
        return Err(aid_mvvm_router::CoordinatorError::EmptyCoordinatorId);
    }
    Ok(bundle)
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen]
pub struct WasmSpikeApp {
    inner: SpikeStore,
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen]
impl WasmSpikeApp {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Self {
        Self {
            inner: SpikeStore::new_initial(),
        }
    }

    #[wasm_bindgen]
    pub fn snapshot(&self) -> Result<tsify::Ts<Snapshot>, SpikeError> {
        tsify::Ts::from_rust(&self.inner.current_snapshot()).map_err(|err| {
            SpikeError::SerializationFailed {
                message: err.to_string(),
            }
        })
    }

    #[wasm_bindgen]
    pub fn dispatch(
        &self,
        event: tsify::Ts<Event>,
    ) -> Result<tsify::Ts<TransitionOutcome>, SpikeError> {
        let event = event
            .to_rust()
            .map_err(|err| SpikeError::SerializationFailed {
                message: err.to_string(),
            })?;
        let outcome = self.inner.dispatch_event(event)?;
        tsify::Ts::from_rust(&outcome).map_err(|err| SpikeError::SerializationFailed {
            message: err.to_string(),
        })
    }

    #[wasm_bindgen]
    pub fn add_observer(&self, callback: js_sys::Function) {
        self.inner.add_observer(callback);
    }
}

#[cfg(target_arch = "wasm32")]
impl Default for WasmSpikeApp {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen]
pub fn parse_route(path: String) -> Result<tsify::Ts<Route>, SpikeError> {
    let route = SpikeStore::parse_route_path(&path)?;
    tsify::Ts::from_rust(&route).map_err(|err| SpikeError::SerializationFailed {
        message: err.to_string(),
    })
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen]
pub fn echo_core_bundle(
    bundle: tsify::Ts<CoreBoundaryBundle>,
) -> Result<tsify::Ts<CoreBoundaryBundle>, SpikeError> {
    let bundle = bundle
        .to_rust()
        .map_err(|err| SpikeError::SerializationFailed {
            message: err.to_string(),
        })?;
    if !bundle.effect_id.is_valid() {
        return Err(SpikeError::SerializationFailed {
            message: "effect id must not be empty".to_owned(),
        });
    }
    tsify::Ts::from_rust(&bundle).map_err(|err| SpikeError::SerializationFailed {
        message: err.to_string(),
    })
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen]
pub fn sample_core_error() -> Result<tsify::Ts<aid_mvvm_core::CoreError>, SpikeError> {
    tsify::Ts::from_rust(&aid_mvvm_core::CoreError::EmptyEffectId).map_err(|err| {
        SpikeError::SerializationFailed {
            message: err.to_string(),
        }
    })
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen]
pub fn echo_router_bundle(
    bundle: tsify::Ts<RouterBoundaryBundle>,
) -> Result<tsify::Ts<RouterBoundaryBundle>, SpikeError> {
    let bundle = bundle
        .to_rust()
        .map_err(|err| SpikeError::SerializationFailed {
            message: err.to_string(),
        })?;
    if !bundle.tab_id.is_valid() {
        return Err(SpikeError::SerializationFailed {
            message: "tab id must not be empty".to_owned(),
        });
    }
    bundle
        .param
        .validate()
        .map_err(|err| SpikeError::SerializationFailed {
            message: err.to_string(),
        })?;
    bundle
        .route
        .validate()
        .map_err(|err| SpikeError::SerializationFailed {
            message: err.to_string(),
        })?;
    tsify::Ts::from_rust(&bundle).map_err(|err| SpikeError::SerializationFailed {
        message: err.to_string(),
    })
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen]
pub fn sample_router_error() -> Result<tsify::Ts<aid_mvvm_router::RouterError>, SpikeError> {
    tsify::Ts::from_rust(&aid_mvvm_router::RouterError::EmptyTabId).map_err(|err| {
        SpikeError::SerializationFailed {
            message: err.to_string(),
        }
    })
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen]
pub fn echo_guard_bundle(
    bundle: tsify::Ts<GuardBoundaryBundle>,
) -> Result<tsify::Ts<GuardBoundaryBundle>, SpikeError> {
    let bundle = bundle
        .to_rust()
        .map_err(|err| SpikeError::SerializationFailed {
            message: err.to_string(),
        })?;
    if let aid_mvvm_router::GuardDecision::Deny { reason } = &bundle.decision {
        return Err(SpikeError::SerializationFailed {
            message: format!("navigation denied by guard: {reason}"),
        });
    }
    tsify::Ts::from_rust(&bundle).map_err(|err| SpikeError::SerializationFailed {
        message: err.to_string(),
    })
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen]
pub fn sample_guard_error() -> Result<tsify::Ts<aid_mvvm_router::GuardError>, SpikeError> {
    tsify::Ts::from_rust(&aid_mvvm_router::GuardError::Denied {
        reason: "denied".to_owned(),
    })
    .map_err(|err| SpikeError::SerializationFailed {
        message: err.to_string(),
    })
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen]
pub fn sample_guard_and_deep_link_errors()
-> Result<tsify::Ts<aid_mvvm_router::DeepLinkError>, SpikeError> {
    tsify::Ts::from_rust(&aid_mvvm_router::DeepLinkError::Unknown {
        path: "/unknown".to_owned(),
    })
    .map_err(|err| SpikeError::SerializationFailed {
        message: err.to_string(),
    })
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen]
pub fn echo_coordinator_bundle(
    bundle: tsify::Ts<CoordinatorBoundaryBundle>,
) -> Result<tsify::Ts<CoordinatorBoundaryBundle>, SpikeError> {
    let bundle = bundle
        .to_rust()
        .map_err(|err| SpikeError::SerializationFailed {
            message: err.to_string(),
        })?;
    if !bundle.id.is_valid() {
        return Err(SpikeError::SerializationFailed {
            message: "coordinator id must not be empty".to_owned(),
        });
    }
    tsify::Ts::from_rust(&bundle).map_err(|err| SpikeError::SerializationFailed {
        message: err.to_string(),
    })
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen]
pub fn sample_coordinator_error() -> Result<tsify::Ts<aid_mvvm_router::CoordinatorError>, SpikeError>
{
    tsify::Ts::from_rust(&aid_mvvm_router::CoordinatorError::EmptyCoordinatorId).map_err(|err| {
        SpikeError::SerializationFailed {
            message: err.to_string(),
        }
    })
}
