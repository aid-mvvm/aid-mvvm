use crate::effect::EffectId;
use crate::error::CoreError;
use serde::{Deserialize, Serialize, de::DeserializeOwned};

#[cfg_attr(
    all(feature = "uniffi", not(target_arch = "wasm32")),
    derive(uniffi::Record)
)]
#[cfg_attr(all(feature = "wasm", target_arch = "wasm32"), derive(tsify::Tsify))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Header {
    pub name: String,
    pub value: String,
}

#[cfg_attr(
    all(feature = "uniffi", not(target_arch = "wasm32")),
    derive(uniffi::Enum)
)]
#[cfg_attr(all(feature = "wasm", target_arch = "wasm32"), derive(tsify::Tsify))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ApiMethod {
    Get,
    Post,
    Put,
    Patch,
    Delete,
}

#[cfg_attr(
    all(feature = "uniffi", not(target_arch = "wasm32")),
    derive(uniffi::Record)
)]
#[cfg_attr(all(feature = "wasm", target_arch = "wasm32"), derive(tsify::Tsify))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ApiRequest {
    pub effect_id: EffectId,
    pub method: ApiMethod,
    pub path: String,
    pub headers: Vec<Header>,
    pub body: Option<Vec<u8>>,
}

impl ApiRequest {
    pub fn new(
        effect_id: EffectId,
        method: ApiMethod,
        path: impl Into<String>,
    ) -> Result<Self, CoreError> {
        let path = path.into();
        if path.is_empty() || !path.starts_with('/') {
            return Err(CoreError::InvalidApiRequest {
                message: "path must be non-empty and start with '/'".to_owned(),
            });
        }
        Ok(Self {
            effect_id,
            method,
            path,
            headers: Vec::new(),
            body: None,
        })
    }

    pub fn with_header(
        mut self,
        name: impl Into<String>,
        value: impl Into<String>,
    ) -> Result<Self, CoreError> {
        let name = name.into();
        if name.trim().is_empty() {
            return Err(CoreError::InvalidApiRequest {
                message: "header name must not be empty".to_owned(),
            });
        }
        self.headers.push(Header {
            name,
            value: value.into(),
        });
        Ok(self)
    }

    pub fn with_body(mut self, body: Vec<u8>) -> Self {
        self.body = Some(body);
        self
    }

    pub fn with_json_body<T: Serialize>(mut self, value: &T) -> Result<Self, CoreError> {
        let bytes = serde_json::to_vec(value).map_err(|err| CoreError::InvalidApiRequest {
            message: format!("failed to serialize json body: {err}"),
        })?;
        if !self
            .headers
            .iter()
            .any(|header| header.name.eq_ignore_ascii_case("content-type"))
        {
            self.headers.push(Header {
                name: "Content-Type".to_owned(),
                value: "application/json".to_owned(),
            });
        }
        self.body = Some(bytes);
        Ok(self)
    }
}

#[cfg_attr(
    all(feature = "uniffi", not(target_arch = "wasm32")),
    derive(uniffi::Record)
)]
#[cfg_attr(all(feature = "wasm", target_arch = "wasm32"), derive(tsify::Tsify))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ApiResponse {
    pub effect_id: EffectId,
    pub status: u16,
    pub headers: Vec<Header>,
    pub body: Vec<u8>,
}

impl ApiResponse {
    pub fn is_success(&self) -> bool {
        (200..300).contains(&self.status)
    }

    pub fn parse_json<T: DeserializeOwned>(&self) -> Result<T, CoreError> {
        serde_json::from_slice(&self.body).map_err(|err| CoreError::ResponseParseFailed {
            message: format!("failed to parse json response: {err}"),
        })
    }
}

pub trait ResponseParser<Event> {
    fn parse_response(&self, response: &ApiResponse) -> Result<Event, CoreError>;
}
