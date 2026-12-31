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
- `src/bindings/wasm_facade.rs` — WASM/TypeScript facade (SampleApp).
- `src/bin/generate_bindings.rs` — Swift/Kotlin binding generator CLI.
- `scripts/build-wasm-bindings.sh` — WASM/TypeScript binding build.
- `scripts/check-wasm-types.sh` — strict TypeScript check of the
  generated declarations.
- `tests/wasm/` — Node.js tests for the generated WASM bindings.
- `tests/wasm-types/` — TypeScript consumer file and pinned TypeScript
  compiler.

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

## WASM and TypeScript bindings

- For wasm32 targets the crate enables the framework wasm feature (tsify and
  wasm-bindgen) on aid-mvvm-core and aid-mvvm-router; native targets keep
  the uniffi feature.
- `src/bindings/wasm_facade.rs` exports the same SampleApp surface as the
  UniFFI facade: constructor, config, snapshot, navigationState,
  activeEffectIds, dispatch, submitEffectResult, submitApiResponse,
  addObserver, removeObserver, and close. Method names are camelCase in JS.
- `AppDispatchOutcome.queued` is the core queued flag.
- Errors are thrown as typed objects tagged with kind, for example
  `{ kind: "empty_item_id" }`. Invalid binding input throws
  `{ kind: "invalid_argument", message }`.
- `addObserver` takes a JS callback that receives an AppSnapshot. A dispatch
  from inside the callback is queued and returns `queued` true. If the
  callback throws, the exception is rethrown asynchronously through
  `queueMicrotask`, and the dispatch still completes.

## Build WASM bindings

    samples/sample-client-core/scripts/build-wasm-bindings.sh \
        [--out-dir DIR] [--target nodejs|bundler|web]

Builds the release wasm32-unknown-unknown library and runs wasm-bindgen
with `--typescript`. The default output is
`samples/sample-client-core/generated/wasm` and the default target is
nodejs. The script uses a wasm-bindgen CLI whose version matches the
wasm-bindgen crate in Cargo.lock: one on PATH, a cached copy, a prebuilt
release download, or `cargo install` as a fallback. It fails if no
matching CLI can be obtained.

Distribute the whole output directory together:
`sample_client_core.js`, `sample_client_core.d.ts`,
`sample_client_core_bg.wasm`, `sample_client_core_bg.wasm.d.ts`, and
the `snippets/` directory. The generated JavaScript loads a helper
from `snippets/` that rethrows exceptions from observer callbacks.
Copying only some of these files produces an incomplete package. The
build script fails if these expected files are missing.

## WASM binding tests

    scripts/verify.sh

`scripts/verify.d/sample-client-core.sh` builds the WASM bindings, runs
the Node.js tests in `tests/wasm` against the generated nodejs bindings,
and type-checks the generated declarations with the TypeScript compiler
pinned in `tests/wasm-types/package-lock.json` (5.9.3).
Requirements: the wasm32-unknown-unknown Rust target, Node.js, npm, and
either a matching wasm-bindgen CLI, curl for the prebuilt download, or
`cargo install`.

The standalone type-check command is:

    samples/sample-client-core/scripts/check-wasm-types.sh [BINDINGS_DIR]

It installs the pinned compiler into a temporary directory and runs
`tsc --noEmit` in strict mode on the generated `.d.ts` files and
`tests/wasm-types/consumer.ts`. The default `BINDINGS_DIR` is
`samples/sample-client-core/generated/wasm`. It fails on type errors.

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
the compiled library, duplicate symbol/type verification, the wasm32 build,
wasm-bindgen generation, Node.js execution of the generated bindings, and
TypeScript checking of the generated declarations. Kotlin CI compiles the
generated Kotlin bindings with `kotlinc`.

## What cannot run without Apple / JVM toolchains

Running the Kotlin bindings on the JVM, and `swiftc` compilation and runtime
execution. Compiling and running Swift, and running Kotlin bindings, still
require the corresponding toolchains outside the default Linux verification.
