use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum CoreError {
    #[error("effect id must not be empty")]
    EmptyEffectId,
    #[error("duplicate effect id: {effect_id}")]
    DuplicateEffectId { effect_id: String },
    #[error("invalid api request: {message}")]
    InvalidApiRequest { message: String },
    #[error("failed to parse response: {message}")]
    ResponseParseFailed { message: String },
    #[error("screen is closed")]
    ScreenClosed,
    #[error("reducer failed: {message}")]
    ReducerFailed { message: String },
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum StoreError<E> {
    #[error(transparent)]
    Core(#[from] CoreError),
    #[error("reducer failed: {0:?}")]
    Reducer(E),
}
