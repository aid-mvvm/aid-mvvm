# sample-client-core

Standalone, generic sample client core built on `aid-mvvm-core` and
`aid-mvvm-router`. It lives outside the framework workspace and does not
modify either framework crate.

## Layout

- `src/config.rs` — validated `SampleConfig`.
- `src/types.rs` — boundary types, events, effects, and `SampleError`.
- `src/navigation.rs` — `SampleRoute` implementation and navigation projection.
- `src/reducer.rs` — deterministic reducer and catalog response parser.
- `src/engine.rs` — target-independent `SampleClientCore` wrapping `Store`.
- `src/bindings/uniffi_facade.rs` — native UniFFI facade (`SampleApp`).
- `src/bin/generate_bindings.rs` — Swift/Kotlin binding generator CLI.

## Build

```sh
cargo build --manifest-path samples/sample-client-core/Cargo.toml --lib --locked
```

This produces a single native `cdylib` (`libsample_client_core`).

## Generate bindings

```sh
samples/sample-client-core/scripts/generate-bindings.sh --out-dir samples/sample-client-core/generated
```

The script builds the `cdylib`, locates it, and runs `generate-bindings`
with `crate_filter: None` so app and framework bindings are generated from
the single compiled library.

## Queued-event dispatch

`SampleClientCore` tracks dispatch depth with a thread-local `Cell<usize>`
RAII guard. `queued` is true only for a re-entrant call on the same thread
while that thread is already dispatching, and only when the call was not
ignored. A nested dispatch made from an observer during an active dispatch
is queued by the core store; the nested caller receives `queued == true`
and empty `effects`, while the first caller receives effects from both
events and the final snapshot. A concurrent call from another thread that
the store queues still returns empty effects and the snapshot from the
moment it was queued, and the in-progress dispatch applies the event, but
`queued` is false for that concurrent caller. The core outcome does not say
whether a concurrent call was queued.

## API response effect id matching

`SampleClientCore::submit_api_response` requires the `effect_id` argument to
match `response.effect_id`; a mismatch returns an ignored outcome without
calling the store. Matching responses are passed to the store, which
ignores stale, unknown, or duplicate ids.

## What runs on Linux / CI

Native Rust UniFFI facade tests, Swift/Kotlin UniFFI binding generation from
the compiled library, and duplicate symbol/type verification.

## What cannot run without Apple / JVM toolchains

`swiftc` compilation and runtime execution, and `kotlinc` compilation and
runtime execution.
