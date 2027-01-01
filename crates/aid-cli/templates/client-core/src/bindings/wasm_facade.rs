use wasm_bindgen::prelude::*;

use crate::config::{AppConfig, AppError};
use crate::engine::{AppEvent, ClientCore};

fn error_to_js(err: AppError) -> JsValue {
    serde_wasm_bindgen::to_value(&serde_json::json!({ "kind": "invalid_config", "message": err.to_string() }))
        .unwrap_or_else(|_| JsValue::from_str(&err.to_string()))
}

#[wasm_bindgen]
pub struct App {
    core: ClientCore,
}

#[wasm_bindgen]
impl App {
    #[wasm_bindgen(constructor)]
    pub fn new(config: tsify::Ts<AppConfig>) -> Result<App, JsValue> {
        let config: AppConfig = serde_wasm_bindgen::from_value(serde_wasm_bindgen::to_value(&config).map_err(|e| JsValue::from_str(&e.to_string()))?).map_err(|e| JsValue::from_str(&e.to_string()))?;
        Ok(Self { core: ClientCore::new(config).map_err(error_to_js)? })
    }
    pub fn config(&self) -> Result<tsify::Ts<AppConfig>, JsValue> {
        serde_wasm_bindgen::to_value(&self.core.config()).map_err(|e| JsValue::from_str(&e.to_string()))
    }
    pub fn active_effect_ids(&self) -> Result<JsValue, JsValue> {
        serde_wasm_bindgen::to_value(&self.core.active_effect_ids()).map_err(|e| JsValue::from_str(&e.to_string()))
    }
    pub fn dispatch(&self, event: tsify::Ts<AppEvent>) -> Result<JsValue, JsValue> {
        let event: AppEvent = serde_wasm_bindgen::from_value(serde_wasm_bindgen::to_value(&event).map_err(|e| JsValue::from_str(&e.to_string()))?).map_err(|e| JsValue::from_str(&e.to_string()))?;
        serde_wasm_bindgen::to_value(&self.core.dispatch(event)).map_err(|e| JsValue::from_str(&e.to_string()))
    }
    pub fn close(&self) -> Result<JsValue, JsValue> {
        serde_wasm_bindgen::to_value(&self.core.close()).map_err(|e| JsValue::from_str(&e.to_string()))
    }
}
