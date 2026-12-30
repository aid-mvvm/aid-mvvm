# sample-client-core

Standalone, generic sample client core built on `aid-mvvm-core` and
`aid-mvvm-router`. It lives outside the framework workspace and depends on the
framework crates.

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

`AppDispatchOutcome.queued` is copied from the core `DispatchOutcome`.
It is true when the store queued this call because another dispatch was in
progress, including a same-thread re-entrant dispatch from an observer and a
cross-thread dispatch. The queued caller receives empty `effects` and the
snapshot from the moment it was queued, while the first caller receives the
combined effects and the final snapshot. `queued` is false when the call ran
immediately, including when it drained other queued events, and false when
the outcome was ignored.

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
