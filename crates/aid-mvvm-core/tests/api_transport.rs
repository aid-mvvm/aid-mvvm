//! Integration tests for ApiRequest construction, ApiResponse parsing,
//! and dispatching parsed responses through the store.

use aid_mvvm_core::{
    ApiMethod, ApiRequest, ApiResponse, CoreError, EffectId, HasEffectId, Reducer, Store,
    StoreError, Transition,
};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Payload {
    value: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ApiState {
    value: i32,
}

impl ApiState {
    fn new() -> Self {
        Self { value: 0 }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum ApiEvent {
    Start { effect_id: String },
    SetValue(i32),
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ApiEffect {
    id: EffectId,
}

impl HasEffectId for ApiEffect {
    fn effect_id(&self) -> &EffectId {
        &self.id
    }
}

#[derive(Debug, Clone, Default)]
struct ApiReducer;

impl Reducer for ApiReducer {
    type State = ApiState;
    type Event = ApiEvent;
    type Effect = ApiEffect;
    type Error = String;

    fn reduce(
        &self,
        state: &Self::State,
        event: Self::Event,
    ) -> Result<Transition<Self::State, Self::Effect>, Self::Error> {
        match event {
            ApiEvent::Start { effect_id } => {
                let id = EffectId::new(effect_id).map_err(|err| err.to_string())?;
                Ok(Transition::new(state.clone(), vec![ApiEffect { id }]))
            }
            ApiEvent::SetValue(value) => {
                let mut next = state.clone();
                next.value = value;
                Ok(Transition::state_only(next))
            }
        }
    }
}

#[derive(Debug, Clone, Default)]
struct ValueParser;

impl aid_mvvm_core::ResponseParser<ApiEvent> for ValueParser {
    fn parse_response(&self, response: &ApiResponse) -> Result<ApiEvent, CoreError> {
        let payload: Payload = response.parse_json()?;
        Ok(ApiEvent::SetValue(payload.value))
    }
}

fn response(effect_id: &str, body: Vec<u8>) -> Result<ApiResponse, Box<dyn std::error::Error>> {
    Ok(ApiResponse {
        effect_id: EffectId::new(effect_id)?,
        status: 200,
        headers: Vec::new(),
        body,
    })
}

#[test]
fn building_api_request_with_method_path_headers_and_json_body()
-> Result<(), Box<dyn std::error::Error>> {
    let payload = Payload { value: 42 };
    let request = ApiRequest::new(EffectId::new("req-1")?, ApiMethod::Post, "/items")?
        .with_header("X-Trace", "trace-1")?
        .with_header("X-Second", "second")?
        .with_json_body(&payload)?;

    assert_eq!(request.effect_id.as_str(), "req-1");
    assert_eq!(request.method, ApiMethod::Post);
    assert_eq!(request.path, "/items");
    assert_eq!(request.headers.len(), 3);
    match request.headers.first() {
        Some(header) => {
            assert_eq!(header.name, "X-Trace");
            assert_eq!(header.value, "trace-1");
        }
        None => return Err("expected first header".into()),
    }
    match request.headers.get(1) {
        Some(header) => {
            assert_eq!(header.name, "X-Second");
            assert_eq!(header.value, "second");
        }
        None => return Err("expected second header".into()),
    }
    match request.headers.get(2) {
        Some(header) => {
            assert_eq!(header.name, "Content-Type");
            assert_eq!(header.value, "application/json");
        }
        None => return Err("expected Content-Type header".into()),
    }
    let expected_body = serde_json::to_vec(&payload)?;
    assert_eq!(request.body.as_deref(), Some(expected_body.as_slice()));
    Ok(())
}

#[test]
fn invalid_api_request_paths_return_invalid_api_request() -> Result<(), Box<dyn std::error::Error>>
{
    for path in ["", "items", "relative/path"] {
        match ApiRequest::new(EffectId::new("req-1")?, ApiMethod::Get, path) {
            Err(CoreError::InvalidApiRequest { .. }) => {}
            Err(other) => {
                return Err(
                    format!("expected InvalidApiRequest for {path:?}, got {other:?}").into(),
                );
            }
            Ok(_) => {
                return Err(format!("expected InvalidApiRequest for {path:?}, got success").into());
            }
        }
    }
    Ok(())
}

#[test]
fn empty_header_name_returns_invalid_api_request() -> Result<(), Box<dyn std::error::Error>> {
    let request = ApiRequest::new(EffectId::new("req-1")?, ApiMethod::Get, "/items")?;
    match request.with_header("   ", "value") {
        Err(CoreError::InvalidApiRequest { .. }) => Ok(()),
        Err(other) => Err(format!("expected InvalidApiRequest, got {other:?}").into()),
        Ok(_) => Err("expected InvalidApiRequest, got success".into()),
    }
}

#[test]
fn dispatch_api_response_parses_valid_response_and_updates_state()
-> Result<(), Box<dyn std::error::Error>> {
    let store = Store::new(ApiReducer, ApiState::new());
    store.dispatch(ApiEvent::Start {
        effect_id: "req-1".to_owned(),
    })?;

    let body = serde_json::to_vec(&Payload { value: 42 })?;
    let outcome = store.dispatch_api_response(&response("req-1", body)?, &ValueParser)?;
    assert!(!outcome.ignored);
    assert_eq!(outcome.snapshot.state.value, 42);
    assert_eq!(outcome.snapshot.revision, 2);
    assert!(store.active_effect_ids().is_empty());
    Ok(())
}

#[test]
fn malformed_response_returns_parse_failed_without_mutating_state()
-> Result<(), Box<dyn std::error::Error>> {
    let store = Store::new(ApiReducer, ApiState::new());
    store.dispatch(ApiEvent::Start {
        effect_id: "req-1".to_owned(),
    })?;
    let before = store.snapshot();

    match store.dispatch_api_response(&response("req-1", b"not json".to_vec())?, &ValueParser) {
        Err(StoreError::Core(CoreError::ResponseParseFailed { .. })) => {}
        Err(other) => return Err(format!("expected ResponseParseFailed, got {other:?}").into()),
        Ok(_) => return Err("expected ResponseParseFailed, got success".into()),
    }

    assert_eq!(store.snapshot(), before);
    assert_eq!(store.active_effect_ids().len(), 1);
    Ok(())
}

#[test]
fn dispatch_api_response_ignores_stale_effect_id_without_parsing()
-> Result<(), Box<dyn std::error::Error>> {
    let store = Store::new(ApiReducer, ApiState::new());
    store.dispatch(ApiEvent::SetValue(5))?;
    let before = store.snapshot();

    // Malformed body would fail parsing if the stale check did not run first.
    let outcome =
        store.dispatch_api_response(&response("unknown", b"not json".to_vec())?, &ValueParser)?;
    assert!(outcome.ignored);
    assert_eq!(outcome.snapshot, before);
    assert_eq!(store.snapshot(), before);
    Ok(())
}

#[test]
fn dispatch_api_response_ignores_cancelled_effect_id_after_close()
-> Result<(), Box<dyn std::error::Error>> {
    let store = Store::new(ApiReducer, ApiState::new());
    store.dispatch(ApiEvent::Start {
        effect_id: "req-1".to_owned(),
    })?;
    store.close_screen();
    let before = store.snapshot();

    let body = serde_json::to_vec(&Payload { value: 99 })?;
    let outcome = store.dispatch_api_response(&response("req-1", body)?, &ValueParser)?;
    assert!(outcome.ignored);
    assert_eq!(outcome.snapshot, before);
    assert_eq!(store.snapshot(), before);
    Ok(())
}
