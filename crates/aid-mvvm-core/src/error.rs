use serde::{Deserialize, Serialize};

#[cfg_attr(
    all(feature = "uniffi", not(target_arch = "wasm32")),
    derive(uniffi::Error)
)]
#[cfg_attr(all(feature = "wasm", target_arch = "wasm32"), derive(tsify::Tsify))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum CoreError {
    #[error("effect id must not be empty")]
    EmptyEffectId,
    #[error("screen id must not be empty")]
    EmptyScreenId,
    #[error("duplicate effect id: {effect_id}")]
    DuplicateEffectId { effect_id: String },
    #[error("invalid api request: {message}")]
    InvalidApiRequest { message: String },
    #[error("failed to parse response: {message}")]
    ResponseParseFailed { message: String },
    #[error("screen is closed")]
    ScreenClosed,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum StoreError<E> {
    #[error(transparent)]
    Core(#[from] CoreError),
    #[error("reducer failed: {0:?}")]
    Reducer(E),
}
