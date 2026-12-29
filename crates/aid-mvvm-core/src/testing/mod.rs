pub mod golden;
pub mod reducer;

#[cfg(not(target_arch = "wasm32"))]
pub mod golden_io;

pub use golden::{
    GOLDEN_SCHEMA_VERSION, GoldenErrorRecord, GoldenInput, GoldenParseResult, GoldenReplayError,
    GoldenReplayResult, GoldenSequence, GoldenStep, GoldenStepOutcome, parse_golden_sequence,
    record_golden_sequence, replay_golden_sequence, serialize_golden_sequence,
};
pub use reducer::{
    ReducerErrorVerifyResult, ReducerMismatch, ReducerVerifyResult, verify_reducer_error,
    verify_reducer_transition,
};

#[cfg(not(target_arch = "wasm32"))]
pub use golden_io::{update_golden_file, verify_golden_file};
