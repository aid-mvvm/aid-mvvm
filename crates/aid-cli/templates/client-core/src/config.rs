use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(not(target_arch = "wasm32"), derive(uniffi::Record))]
#[cfg_attr(target_arch = "wasm32", derive(tsify::Tsify))]
#[serde(rename_all = "snake_case")]
pub struct AppConfig {
    pub api_base_url: String,
    pub environment: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[cfg_attr(not(target_arch = "wasm32"), derive(uniffi::Error))]
pub enum AppError {
    #[error("invalid config: {message}")]
    InvalidConfig { message: String },
    #[error("domain error: {message}")]
    Domain { message: String },
}

impl AppConfig {
    pub fn validate(&self) -> Result<(), AppError> {
        if self.api_base_url.is_empty()
            || !(self.api_base_url.starts_with("http://") || self.api_base_url.starts_with("https://"))
        {
            return Err(AppError::InvalidConfig {
                message: "api_base_url must be a non-empty http(s) URL".to_string(),
            });
        }
        if self.environment.trim().is_empty() {
            return Err(AppError::InvalidConfig {
                message: "environment must not be empty".to_string(),
            });
        }
        Ok(())
    }
}
