use serde::{Deserialize, Serialize};

use crate::types::SampleError;

#[cfg_attr(not(target_arch = "wasm32"), derive(uniffi::Record))]
#[cfg_attr(target_arch = "wasm32", derive(tsify::Tsify))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SampleConfig {
    pub api_base_url: String,
    pub environment: String,
    pub max_items: u32,
}

impl SampleConfig {
    pub fn validate(&self) -> Result<(), SampleError> {
        if self.api_base_url.is_empty()
            || !(self.api_base_url.starts_with("http://")
                || self.api_base_url.starts_with("https://"))
        {
            return Err(SampleError::InvalidConfig {
                message: "api_base_url must be non-empty and start with http:// or https://"
                    .to_owned(),
            });
        }
        if self.environment.trim().is_empty() {
            return Err(SampleError::InvalidConfig {
                message: "environment must not be empty".to_owned(),
            });
        }
        if self.max_items == 0 {
            return Err(SampleError::InvalidConfig {
                message: "max_items must be greater than zero".to_owned(),
            });
        }
        Ok(())
    }
}
