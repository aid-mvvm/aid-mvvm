use aid_mvvm_core::{ApiRequest, ApiResponse, EffectId, Observer, ObserverId, Snapshot};
use aid_mvvm_router::ResolvedNavigationTransition;
use js_sys::{Function, Object, Reflect};
use serde::Serialize;
use wasm_bindgen::prelude::*;

use crate::config::SampleConfig;
use crate::engine::SampleClientCore;
use crate::features::gallery::{
    GalleryClientCore, GalleryDispatchOutcome, GalleryError, GalleryEvent, GalleryNavigationState,
    GallerySnapshot, GalleryState,
};
use crate::features::items::{
    ItemsClientCore, ItemsDispatchOutcome, ItemsError, ItemsEvent, ItemsNavigationState,
    ItemsSnapshot, ItemsState,
};
use crate::types::{
    AppDispatchOutcome, AppNavigationState, AppSnapshot, SampleError, SampleEvent, SampleState,
};

#[wasm_bindgen(js_name = resolveNavigationTransitionReducedMotion)]
pub fn resolve_navigation_transition_reduced_motion(
    resolved: tsify::Ts<ResolvedNavigationTransition>,
    reduced_motion: bool,
) -> Result<tsify::Ts<ResolvedNavigationTransition>, JsValue> {
    let resolved = from_ts(resolved)?;
    let resolved = aid_mvvm_router::resolve_transition_for_reduced_motion(resolved, reduced_motion)
        .map_err(SampleError::from)
        .map_err(error_to_js)?;
    to_ts(&resolved)
}

#[wasm_bindgen(js_name = reconstructedStackRoutes)]
pub fn reconstructed_stack_routes(
    stack: tsify::Ts<aid_mvvm_router::SerializedReconstructedStack>,
) -> Result<JsValue, JsValue> {
    let stack = from_ts(stack)?;
    let routes: Vec<aid_mvvm_router::SerializedRoute> = stack
        .entries
        .iter()
        .map(|entry| entry.route.clone())
        .collect();
    serde_wasm_bindgen::to_value(&routes).map_err(|err| invalid_argument(err.to_string()))
}

#[wasm_bindgen(js_name = bundledHierarchyResponse)]
pub fn bundled_hierarchy_response(
    request: tsify::Ts<ApiRequest>,
) -> Result<tsify::Ts<ApiResponse>, JsValue> {
    let request = from_ts(request)?;
    let response = crate::bundled_hierarchy_response(&request);
    to_ts(&response)
}

fn invalid_argument(message: String) -> JsValue {
    let object = Object::new();
    let _ = Reflect::set(
        &object,
        &JsValue::from_str("kind"),
        &JsValue::from_str("invalid_argument"),
    );
    let _ = Reflect::set(
        &object,
        &JsValue::from_str("message"),
        &JsValue::from_str(&message),
    );
    object.into()
}

fn error_to_js(error: SampleError) -> JsValue {
    serde_wasm_bindgen::to_value(&error).unwrap_or_else(|_| JsValue::from_str(&error.to_string()))
}

fn items_error_to_js(error: ItemsError) -> JsValue {
    serde_wasm_bindgen::to_value(&error).unwrap_or_else(|_| JsValue::from_str(&error.to_string()))
}

fn gallery_error_to_js(error: GalleryError) -> JsValue {
    serde_wasm_bindgen::to_value(&error).unwrap_or_else(|_| JsValue::from_str(&error.to_string()))
}

fn to_ts<T: serde::Serialize + tsify::Tsify>(value: &T) -> Result<tsify::Ts<T>, JsValue> {
    tsify::Ts::from_rust(value).map_err(|err| invalid_argument(err.to_string()))
}

fn from_ts<T>(value: tsify::Ts<T>) -> Result<T, JsValue>
where
    T: serde::de::DeserializeOwned + tsify::Tsify,
    <T as tsify::Tsify>::JsType: Clone,
{
    value
        .to_rust()
        .map_err(|err| invalid_argument(err.to_string()))
}

#[wasm_bindgen(
    inline_js = "export function rethrowLater(error) { queueMicrotask(() => { throw error; }); }"
)]
extern "C" {
    #[wasm_bindgen(js_name = rethrowLater)]
    fn rethrow_later(error: JsValue);
}

struct JsObserver {
    callback: Function,
}

impl Observer<SampleState> for JsObserver {
    fn on_snapshot(&self, snapshot: &Snapshot<SampleState>) {
        let app_snapshot = AppSnapshot {
            revision: snapshot.revision,
            state: snapshot.state.clone(),
            closed: snapshot.closed,
        };
        if let Ok(ts) = tsify::Ts::from_rust(&app_snapshot) {
            let js_value: JsValue = ts.into();
            if let Err(error) = self.callback.call1(&JsValue::NULL, &js_value) {
                rethrow_later(error);
            }
        }
    }
}

#[wasm_bindgen]
pub struct SampleApp {
    core: SampleClientCore,
}

#[wasm_bindgen]
impl SampleApp {
    #[wasm_bindgen(constructor)]
    pub fn new(config: tsify::Ts<SampleConfig>) -> Result<SampleApp, JsValue> {
        let config = from_ts(config)?;
        let core = SampleClientCore::new(config).map_err(error_to_js)?;
        Ok(Self { core })
    }

    pub fn config(&self) -> Result<tsify::Ts<SampleConfig>, JsValue> {
        to_ts(&self.core.config())
    }

    pub fn snapshot(&self) -> Result<tsify::Ts<AppSnapshot>, JsValue> {
        to_ts(&self.core.snapshot())
    }

    #[wasm_bindgen(js_name = navigationState)]
    pub fn navigation_state(&self) -> Result<tsify::Ts<AppNavigationState>, JsValue> {
        to_ts(&self.core.navigation_state())
    }

    #[wasm_bindgen(js_name = activeEffectIds, unchecked_return_type = "EffectId[]")]
    pub fn active_effect_ids(&self) -> Result<JsValue, JsValue> {
        serde_wasm_bindgen::to_value(&self.core.active_effect_ids())
            .map_err(|err| invalid_argument(err.to_string()))
    }

    pub fn dispatch(
        &self,
        event: tsify::Ts<SampleEvent>,
    ) -> Result<tsify::Ts<AppDispatchOutcome>, JsValue> {
        let event = from_ts(event)?;
        let outcome = self.core.dispatch(event).map_err(error_to_js)?;
        to_ts(&outcome)
    }

    #[wasm_bindgen(js_name = submitEffectResult)]
    pub fn submit_effect_result(
        &self,
        effect_id: tsify::Ts<EffectId>,
        event: tsify::Ts<SampleEvent>,
    ) -> Result<tsify::Ts<AppDispatchOutcome>, JsValue> {
        let effect_id = from_ts(effect_id)?;
        let event = from_ts(event)?;
        let outcome = self
            .core
            .submit_effect_result(&effect_id, event)
            .map_err(error_to_js)?;
        to_ts(&outcome)
    }

    #[wasm_bindgen(js_name = submitApiResponse)]
    pub fn submit_api_response(
        &self,
        effect_id: tsify::Ts<EffectId>,
        response: tsify::Ts<ApiResponse>,
    ) -> Result<tsify::Ts<AppDispatchOutcome>, JsValue> {
        let effect_id = from_ts(effect_id)?;
        let response = from_ts(response)?;
        let outcome = self
            .core
            .submit_api_response(&effect_id, response)
            .map_err(error_to_js)?;
        to_ts(&outcome)
    }

    #[wasm_bindgen(js_name = addObserver)]
    pub fn add_observer(
        &self,
        #[wasm_bindgen(unchecked_param_type = "(snapshot: AppSnapshot) => void")]
        callback: Function,
    ) -> Result<tsify::Ts<ObserverId>, JsValue> {
        let observer_id = self.core.add_observer(JsObserver { callback });
        to_ts(&observer_id)
    }

    #[wasm_bindgen(js_name = removeObserver)]
    pub fn remove_observer(&self, observer_id: tsify::Ts<ObserverId>) -> Result<bool, JsValue> {
        let observer_id = from_ts(observer_id)?;
        Ok(self.core.remove_observer(observer_id))
    }

    #[wasm_bindgen(unchecked_return_type = "CancelEffect[]")]
    pub fn close(&self) -> Result<JsValue, JsValue> {
        serde_wasm_bindgen::to_value(&self.core.close())
            .map_err(|err| invalid_argument(err.to_string()))
    }
}

struct JsGalleryObserver {
    callback: Function,
}

impl Observer<GalleryState> for JsGalleryObserver {
    fn on_snapshot(&self, snapshot: &Snapshot<GalleryState>) {
        let gallery_snapshot = GallerySnapshot {
            revision: snapshot.revision,
            state: snapshot.state.clone(),
            closed: snapshot.closed,
        };
        if let Ok(ts) = tsify::Ts::from_rust(&gallery_snapshot) {
            let js_value: JsValue = ts.into();
            if let Err(error) = self.callback.call1(&JsValue::NULL, &js_value) {
                rethrow_later(error);
            }
        }
    }
}

#[wasm_bindgen]
pub struct GalleryApp {
    core: GalleryClientCore,
}

#[wasm_bindgen]
impl GalleryApp {
    #[wasm_bindgen(constructor)]
    pub fn new(config: tsify::Ts<SampleConfig>) -> Result<GalleryApp, JsValue> {
        let config = from_ts(config)?;
        let core = GalleryClientCore::new(config).map_err(gallery_error_to_js)?;
        Ok(Self { core })
    }

    pub fn config(&self) -> Result<tsify::Ts<SampleConfig>, JsValue> {
        to_ts(&self.core.config())
    }

    pub fn snapshot(&self) -> Result<tsify::Ts<GallerySnapshot>, JsValue> {
        to_ts(&self.core.snapshot())
    }

    #[wasm_bindgen(js_name = navigationState)]
    pub fn navigation_state(&self) -> Result<tsify::Ts<GalleryNavigationState>, JsValue> {
        to_ts(&self.core.navigation_state())
    }

    pub fn dispatch(
        &self,
        event: tsify::Ts<GalleryEvent>,
    ) -> Result<tsify::Ts<GalleryDispatchOutcome>, JsValue> {
        let event = from_ts(event)?;
        let outcome = self.core.dispatch(event).map_err(gallery_error_to_js)?;
        to_ts(&outcome)
    }

    #[wasm_bindgen(js_name = addObserver)]
    pub fn add_observer(
        &self,
        #[wasm_bindgen(unchecked_param_type = "(snapshot: GallerySnapshot) => void")]
        callback: Function,
    ) -> Result<tsify::Ts<ObserverId>, JsValue> {
        let observer_id = self.core.add_observer(JsGalleryObserver { callback });
        to_ts(&observer_id)
    }

    #[wasm_bindgen(js_name = removeObserver)]
    pub fn remove_observer(&self, observer_id: tsify::Ts<ObserverId>) -> Result<bool, JsValue> {
        let observer_id = from_ts(observer_id)?;
        Ok(self.core.remove_observer(observer_id))
    }

    #[wasm_bindgen(unchecked_return_type = "CancelEffect[]")]
    pub fn close(&self) -> Result<JsValue, JsValue> {
        serde_wasm_bindgen::to_value(&self.core.close())
            .map_err(|err| invalid_argument(err.to_string()))
    }
}

struct JsItemsObserver {
    callback: Function,
}

impl Observer<ItemsState> for JsItemsObserver {
    fn on_snapshot(&self, snapshot: &Snapshot<ItemsState>) {
        let items_snapshot = ItemsSnapshot {
            revision: snapshot.revision,
            state: snapshot.state.clone(),
            closed: snapshot.closed,
        };
        if let Ok(ts) = tsify::Ts::from_rust(&items_snapshot) {
            let js_value: JsValue = ts.into();
            if let Err(error) = self.callback.call1(&JsValue::NULL, &js_value) {
                rethrow_later(error);
            }
        }
    }
}

#[derive(Debug, Serialize, tsify::Tsify)]
pub struct DispatchWithObserverOutcome {
    pub outcome: ItemsDispatchOutcome,
    pub observer_queued: bool,
}

#[wasm_bindgen]
pub struct ItemsApp {
    core: ItemsClientCore,
}

#[wasm_bindgen]
impl ItemsApp {
    #[wasm_bindgen(constructor)]
    pub fn new(config: tsify::Ts<SampleConfig>) -> Result<ItemsApp, JsValue> {
        let config = from_ts(config)?;
        let core = ItemsClientCore::new(config).map_err(items_error_to_js)?;
        Ok(Self { core })
    }

    pub fn config(&self) -> Result<tsify::Ts<SampleConfig>, JsValue> {
        to_ts(&self.core.config())
    }

    pub fn snapshot(&self) -> Result<tsify::Ts<ItemsSnapshot>, JsValue> {
        to_ts(&self.core.snapshot())
    }

    #[wasm_bindgen(js_name = navigationState)]
    pub fn navigation_state(&self) -> Result<tsify::Ts<ItemsNavigationState>, JsValue> {
        to_ts(&self.core.navigation_state())
    }

    #[wasm_bindgen(js_name = saveTabs)]
    pub fn save_tabs(&self) -> Result<String, JsValue> {
        self.core.save_tabs().map_err(items_error_to_js)
    }

    #[wasm_bindgen(js_name = restoreTabs)]
    pub fn restore_tabs(&self, json: String) -> Result<tsify::Ts<ItemsDispatchOutcome>, JsValue> {
        let outcome = self
            .core
            .dispatch(ItemsEvent::RestoreTabs { json })
            .map_err(items_error_to_js)?;
        to_ts(&outcome)
    }

    #[wasm_bindgen(js_name = activeEffectIds, unchecked_return_type = "EffectId[]")]
    pub fn active_effect_ids(&self) -> Result<JsValue, JsValue> {
        serde_wasm_bindgen::to_value(&self.core.active_effect_ids())
            .map_err(|err| invalid_argument(err.to_string()))
    }

    pub fn dispatch(
        &self,
        event: tsify::Ts<ItemsEvent>,
    ) -> Result<tsify::Ts<ItemsDispatchOutcome>, JsValue> {
        let event = from_ts(event)?;
        let outcome = self.core.dispatch(event).map_err(items_error_to_js)?;
        to_ts(&outcome)
    }

    #[wasm_bindgen(js_name = dispatchWithObserver)]
    pub fn dispatch_with_observer(
        &self,
        event: tsify::Ts<ItemsEvent>,
        queued_event: tsify::Ts<ItemsEvent>,
    ) -> Result<tsify::Ts<DispatchWithObserverOutcome>, JsValue> {
        let event = from_ts(event)?;
        let queued_event = from_ts(queued_event)?;
        let (outcome, inner) = self.core.dispatch_with_observer(event, queued_event);
        let outcome = outcome.map_err(items_error_to_js)?;
        let observer_queued = match inner {
            Some(Ok(queued)) => queued,
            Some(Err(error)) => return Err(items_error_to_js(error)),
            None => false,
        };
        to_ts(&DispatchWithObserverOutcome {
            outcome,
            observer_queued,
        })
    }

    #[wasm_bindgen(js_name = submitEffectResult)]
    pub fn submit_effect_result(
        &self,
        effect_id: tsify::Ts<EffectId>,
        event: tsify::Ts<ItemsEvent>,
    ) -> Result<tsify::Ts<ItemsDispatchOutcome>, JsValue> {
        let effect_id = from_ts(effect_id)?;
        let event = from_ts(event)?;
        let outcome = self
            .core
            .submit_effect_result(&effect_id, event)
            .map_err(items_error_to_js)?;
        to_ts(&outcome)
    }

    #[wasm_bindgen(js_name = submitApiResponse)]
    pub fn submit_api_response(
        &self,
        effect_id: tsify::Ts<EffectId>,
        response: tsify::Ts<ApiResponse>,
    ) -> Result<tsify::Ts<ItemsDispatchOutcome>, JsValue> {
        let effect_id = from_ts(effect_id)?;
        let response = from_ts(response)?;
        let outcome = self
            .core
            .submit_api_response(&effect_id, response)
            .map_err(items_error_to_js)?;
        to_ts(&outcome)
    }

    #[wasm_bindgen(js_name = addObserver)]
    pub fn add_observer(
        &self,
        #[wasm_bindgen(unchecked_param_type = "(snapshot: ItemsSnapshot) => void")]
        callback: Function,
    ) -> Result<tsify::Ts<ObserverId>, JsValue> {
        let observer_id = self.core.add_observer(JsItemsObserver { callback });
        to_ts(&observer_id)
    }

    #[wasm_bindgen(js_name = removeObserver)]
    pub fn remove_observer(&self, observer_id: tsify::Ts<ObserverId>) -> Result<bool, JsValue> {
        let observer_id = from_ts(observer_id)?;
        Ok(self.core.remove_observer(observer_id))
    }

    #[wasm_bindgen(unchecked_return_type = "CancelEffect[]")]
    pub fn close(&self) -> Result<JsValue, JsValue> {
        serde_wasm_bindgen::to_value(&self.core.close())
            .map_err(|err| invalid_argument(err.to_string()))
    }
}
