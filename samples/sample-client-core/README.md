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
- `scripts/pack-wasm-npm.sh` — package the WASM/TypeScript bindings
  as an npm tarball.
- `scripts/package-android-aar.sh` — package the Android AAR.
- `scripts/check-android-aar.sh` — check the AAR with a Gradle
  Android library consumer.
- `scripts/package-xcframework.sh` — package the XCFramework.
- `scripts/check-xcframework.sh` — check the XCFramework with a
  local Swift package consumer.
- `scripts/check-wasm-types.sh` — strict TypeScript check of the
  generated declarations.
- `tests/wasm/` — Node.js tests for the generated WASM bindings.
- `tests/wasm-npm/` — Node.js test that installs the npm tarball.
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

## Package WASM bindings as an npm tarball

    samples/sample-client-core/scripts/pack-wasm-npm.sh \
        [--out-dir DIR] [--target nodejs|bundler|web] [--bindings-dir DIR]

Packages the WASM/TypeScript bindings as a versioned npm tarball with
`npm pack`. The default output directory is
`samples/sample-client-core/generated/npm` and the default target is
`nodejs`. When `--bindings-dir` is omitted, the script builds the
bindings itself. The tarball is named
`sample-client-core-vX.Y.Z-wasm.tgz`, following the client-core
standard name `<prefix>-client-core-vX.Y.Z-wasm.tgz`. `npm pack`
first writes `sample-client-core-X.Y.Z.tgz`, and the script renames
it.

The npm package name is `sample-client-core`. Its `package.json`
version matches the sample crate version in
`samples/sample-client-core/Cargo.toml`. The tarball's `package/`
directory contains `package.json` and the whole wasm-bindgen output:
`sample_client_core.js`, `sample_client_core.d.ts`,
`sample_client_core_bg.wasm`, `sample_client_core_bg.wasm.d.ts`, and
the `snippets/` directory. The package description records the
wasm-bindgen target it was built for. The default is `nodejs`, which
produces CommonJS.

Install the tarball with:

    npm install ./sample-client-core-v0.1.1-wasm.tgz

Then in CommonJS:

    const { SampleApp } = require("sample-client-core");

`tests/wasm-npm/install_tarball.test.cjs` installs the tarball into
a temporary project and calls the sample. `scripts/verify.sh` runs
it through `scripts/verify.d/sample-client-core.sh`. To run it
directly, set `WASM_NPM_TARBALL` to the tarball path and run
`node --test` on that file.

On GitHub-hosted ubuntu-latest runners, the Source Release workflow
produces and validates this tarball for pull requests, manual
dispatches, and tag pushes. Pull requests and manual dispatches run
as dry runs only. A version tag push publishes the tarball as part of
the GitHub Release, with SHA256SUMS covering all release assets.

## Package the Android AAR

    samples/sample-client-core/scripts/package-android-aar.sh \
        [--out-dir DIR]

Cross-compiles the release `cdylib` for `arm64-v8a`, `armeabi-v7a`,
and `x86_64` with cargo-ndk 4.1.2 and Android NDK 29.0.14206865,
generates the Kotlin bindings, compiles them with `kotlinc` against
JNA, and packages an AAR. The default output directory is
`samples/sample-client-core/generated/aar`. The AAR is named
`sample-client-core-vX.Y.Z.aar`, following the client-core standard
name `<prefix>-client-core-vX.Y.Z.aar`, with the version taken from
the sample crate version in `samples/sample-client-core/Cargo.toml`.

Inside the AAR: `AndroidManifest.xml`, `classes.jar` with the compiled
generated Kotlin including the framework bindings, `jni/<abi>/libsample_client_core.so`
for the three ABIs, and `sources/` with the generated Kotlin sources.

Requirements: cargo-ndk 4.1.2, the pinned NDK via `ANDROID_NDK_HOME` or
an SDK containing that NDK, the Android Rust targets, `kotlinc`, a
JDK with the `jar` tool, `JNA_JAR` pointing at a JNA jar, and
`python3`.

Check the AAR with:

    samples/sample-client-core/scripts/check-android-aar.sh AAR_PATH

This creates a minimal Gradle Android library project that depends on
the AAR and compiles Kotlin that references `SampleApp`.

On GitHub-hosted ubuntu-latest runners, the Source Release workflow
has an `android-package` job that builds the AAR and compiles the
Gradle consumer on pull requests, manual runs, and tag pushes.
Pull requests and manual runs are dry runs. On a version tag push,
the publish job attaches the AAR to the GitHub Release, and
`SHA256SUMS` lists every release asset.

## Package the XCFramework

    samples/sample-client-core/scripts/package-xcframework.sh \
        [--out-dir DIR]

Runs on macOS. It builds the release static library for
`aarch64-apple-ios`, `aarch64-apple-ios-sim`, `x86_64-apple-ios`,
`aarch64-apple-darwin`, and `x86_64-apple-darwin`, combines them
with `lipo` into iOS device, iOS simulator, and macOS slices, and
creates one XCFramework with the generated FFI headers and
modulemaps. The default output directory is
`samples/sample-client-core/generated/xcframework`.

The zip is named `sample-client-core-vX.Y.Z.xcframework.zip`, and
the SwiftPM checksum is written beside it as
`sample-client-core-vX.Y.Z.xcframework.checksum`. It also writes
`Package.swift.snippet`, a SwiftPM manifest with a remote binary
target pointing at the release XCFramework zip and its checksum,
plus a source target `SampleClientCore` that compiles the generated
Swift bindings and depends on the binary target
`sample_client_coreFFI`. It writes a local `sample-client-core`
directory that uses the XCFramework by path, and
`sample-client-core-vX.Y.Z-swift.zip` containing `Package.swift`
with the remote binary target and the generated Swift sources.

Check the XCFramework with:

    samples/sample-client-core/scripts/check-xcframework.sh OUT_DIR

This builds the local Swift package and a consumer package that
imports `SampleClientCore` and references `SampleApp`.

SwiftPM identifies a local package by its directory name, so when
using the extracted Swift package archive, place it in a directory
named `sample-client-core` to match the name declared in its
`Package.swift`. A consuming package can then declare a path
dependency on that directory and use the `SampleClientCore`
library product:

    dependencies: [
        .package(path: "../sample-client-core")
    ],
    targets: [
        .executableTarget(
            name: "ConsumerApp",
            dependencies: [
                .product(name: "SampleClientCore", package: "sample-client-core")
            ]
        )
    ]

On GitHub-hosted macos-26 runners, the Source Release workflow has
an `apple-xcframework` job that runs only for release tag pushes
and `workflow_dispatch`, not on pull requests. On a version tag
push, the publish job attaches the XCFramework zip and the Swift
package zip to the GitHub Release, and `SHA256SUMS` lists every
release asset. `workflow_dispatch` is a dry run.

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

## Document tabs

The items feature uses the router `TabWorkspace` for document tabs.

The initial snapshot has a pinned home tab with id `"home"` and title
`"Items"`, showing the items list.

Opening an item detail, with `OpenItem` or a deep link
`/items/detail?id=...`, opens or focuses that item's document tab. The
stable tab id is `item:{item_id}`. If that tab already exists, it is
focused instead of opening a duplicate.

`ItemsState.tabs` is part of the items snapshot over UniFFI and WASM.
`ItemsState.navigation` remains the active tab's navigation projection.
Each document tab stores its own navigation and detail status.

The events `SelectTab`, `CloseTab`, `CloseOtherTabs`, `ReorderTab`,
`SelectNextTab`, and `SelectPreviousTab` operate the workspace.

Navigation and Back apply only to the active tab. Back on a detail tab
whose stack is only the detail root fails because that root cannot be
popped. Select the home tab to return to the list.

Golden coverage includes `fixtures/items/document_tabs_sequence.json`.

Consumers pinned to an older commit keep the old snapshot. When they
update, they must read `state.tabs`, and they must not expect Back on
a detail tab to return to the list.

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
