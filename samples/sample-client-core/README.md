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

    npm install ./sample-client-core-v0.1.2-wasm.tgz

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

## Multi-level deep links

The items sample includes hierarchical deep links that reconstruct a
full stack from the root to the destination, in addition to the
existing `List` and `Detail` routes, which stay intact.

### Routes and manual navigation

The four hierarchical routes, with the `aid-sample://` scheme, are:

- `/collections`
- `/collections/{id}`
- `/collections/{id}/items/{item}`
- `/collections/{id}/items/{item}/details/{detail}`

For example, `aid-sample://collections/c1/items/i1/details/d1`
reconstructs the stack `Collections -> Collection -> Item ->
ItemDetail`. The same screens can also be reached by manual downward
navigation from the items sample with `OpenCollections`,
`OpenCollection`, `OpenCollectionItem`, and `OpenCollectionItemDetail`.

### Per-screen state and loading

Each reconstructed screen entry carries its own `ScreenEntryState`
with a `ScreenLoadStatus` of `Idle`, `Loading`, `Empty`, `Loaded`, or
`Error`. `RetryScreen` reloads a single screen entry. Rust builds the
request as a `LoadScreen` effect and parses responses through
`ResponseParser`; platforms only transport the request and return the
response.

### Loading order

The destination loads first at `High` priority. Ancestors load in
the background at `Background` priority, nearest ancestor first, and
only after the destination settles: each ancestor effect lists the
destination load in its `prerequisite_effect_ids`. Startup does not
emit duplicate loads for screens that are already loading or loaded.

### Cancellation and promotion

`ReplaceDeepLink` replaces the stack and cancels stale loads.
`Back` cancels the removed screen's load and emits
`priority_changes` promoting the revealed screen to `High` with
`clear_prerequisites: true`. `CloseTab` cancels all loads in that
tab. Late or stale results are ignored, and results land only in
their owning screen entry.

### Document tabs and restore

`OpenDeepLink` focuses an existing tab showing the destination, or
opens a new tab with the full reconstructed stack. `RestoreTabs`
restores the full stack and reloads with the visible screen first.

### Bundled dataset and fixtures

The sample ships a deterministic bundled dataset,
`bundled_hierarchy_response` (`bundledHierarchyResponse` in
bindings), so the hierarchy can be exercised without a server. Ten
golden fixtures cover the hierarchy; update them with
`scripts/update-goldens.sh items` and they are replayed through Rust,
UniFFI Swift and Kotlin, and WASM. The `multi-level-deep-link` demo
tour scene exercises the same flow; update it with
`scripts/update-goldens.sh demo`.

### How platforms execute the scheduling metadata

Outcomes carry `effect_schedules`, `priority_changes`, and
`cancelled_effects`. Platforms must:

- Hold any effect whose `prerequisite_effect_ids` are still in flight
  until every prerequisite finishes or fails, or is cleared by a
  priority change.
- Map `High` vs `Background` priority to platform execution: Swift
  `Task(priority: .userInitiated)` vs `.utility`/`.background` on
  iOS/macOS, Kotlin coroutine dispatchers or priority queues on
  Android, and `fetch` `priority: "high"` vs `"low"` or a deferred
  queue on Web.
- Cancel in-flight tasks or requests when their IDs appear in
  `cancelled_effects`, and promote or unblock queued effects when
  `priority_changes` arrives on `Back`.

## Transition gallery

The gallery is an opt-in developer reference for triggering and
checking every transition type from any platform sample, without
duplicating navigation logic in native code. It does not add
automated capture or recording. Platform code dispatches gallery
events and inspects the resolved transition in the snapshot.

### Reaching the gallery from the items sample

Dispatch `ItemsEvent::OpenTransitionGallery`. It sets
`ItemsState.transition_gallery_requested` to `Some(true)` and
leaves the items navigation and document tabs unchanged. The
platform then creates a `GalleryApp`. Existing items flows are
unchanged when the event is not dispatched.

### Exported API

`GalleryApp` is exported through UniFFI and WASM, alongside
`SampleApp` and `ItemsApp`. Its methods are the constructor
(`new(config)`), `config`, `snapshot`, `navigation_state`,
`dispatch`, `add_observer`, `remove_observer`, and `close`.
`GalleryRoute`, `GalleryEvent`, and `GallerySnapshot` are the
boundary types. `GalleryEffect` has a single `Noop` variant that
the reducer never emits.

### Gallery actions

Each action records its `GalleryLastAction` in the snapshot:

- `OpenGallery` — sets `open` and resets to `Menu`; resolves to
  the built-in `reset` fade.
- `CloseGallery` — clears `open` and resets to `Menu`; resolves
  to the built-in `reset` fade.
- `Push { route }` — pushes `route`; resolves to the route
  default or the built-in `push` default.
- `Pop` — pops the active stack; resolves to the reverse of the
  entering transition or the built-in `pop` default.
- `Back` — goes back on the active stack; resolves as `Pop`.
- `PopToRoot` — pops to the root; resolves to the reverse of the
  entering transition or the built-in `pop_to_root` default.
- `SlideLeading` — pushes `SlideDemo` with a `slide` override
  in the `leading` direction.
- `SlideTrailing` — pushes `SlideDemo` with a `slide` override
  in the `trailing` direction.
- `SlideUp` — pushes `SlideDemo` with a `slide` override in the
  `up` direction.
- `SlideDown` — pushes `SlideDemo` with a `slide` override in
  the `down` direction.
- `Fade` — pushes `FadeDemo` with a `fade` override.
- `Scale` — pushes `ScaleDemo` with a `scale` override.
- `Sheet` — presents `SheetDemo` as a configured sheet with
  `medium` and `large` detents and interactive dismissal.
- `FullScreen` — presents `FullScreenDemo` full-screen.
- `Popover` — presents `PopoverDemo` as a popover anchored at
  `gallery-anchor`, falling back to a sheet.
- `Alert` — presents `AlertDemo` as an alert.
- `DismissModal` — dismisses the top modal; resolves to the
  reverse of the entering presentation.
- `DismissAllModals` — dismisses all modals; resolves to the
  reverse of the entering presentation.
- `SwitchTab { tab_id }` — selects a tab in the gallery tab
  workspace; resolves to `none` for a tab switch.
- `OpenDocumentTab` — opens a new document tab rooted at
  `DocumentTabsDemo`; resolves to `document_tab_open`.
- `CloseDocumentTab { tab_id }` — closes a document tab;
  resolves to `document_tab_close`.
- `ReorderDocumentTab { tab_id, to_index }` — reorders a
  document tab; resolves to `document_tab_reorder`.
- `SelectDocumentTab { tab_id }` — selects a document tab;
  resolves to `none` for `document_tab_select`.
- `Replace { route }` — replaces the top route; resolves to
  the built-in `replace` fade.
- `Reset { root }` — resets the stack to `root`; resolves to
  the built-in `reset` fade.
- `ZoomWithSource` — pushes `ZoomDemo { with_source: true }`
  with a `zoom` override for element key `hero`.
- `ZoomWithoutSource` — pushes `ZoomDemo { with_source: false }`
  with a `zoom` override for element key `missing-hero`; the
  platform falls back rather than failing navigation.
- `DeepLink { url }` — parses `url` and resets to that route;
  resolves to `none` for `deep_link`.
- `Restore { json }` — restores a serialized
  `GalleryNavigationState` after validating it; resolves to
  `none` for `restore`.
- `CustomRegistered` — pushes `CustomDemo { registered: true }`
  with a `custom` override named `hero_zoom`, falling back to
  `fade`.
- `CustomUnregistered` — pushes `CustomDemo { registered:
  false }` with the same `custom` override.
- `PerRouteOverride` — pushes `FadeDemo` with no override, so
  the route default supplies `fade`.
- `PerCommandOverride` — pushes `Detail` with a `fade`
  override, which wins over the route default `slide`.
- `ReturnToMenu` — resets to `Menu`; resolves to the built-in
  `reset` fade.

### Overrides

A per-route override is a route default through
`Route::default_transition`, for example `FadeDemo` defaults to
`fade` on push. A per-command override is a transition supplied
with a navigation command; it wins over the route default, as in
`PerCommandOverride`. See `docs/transitions.md` for the full
precedence order.

### Document tabs

The gallery uses the router tab workspace from the document tabs
work, in a tab workspace separate from the items tab workspace.
Its home tab is pinned, titled `Gallery`, and has id
`gallery:menu`. `OpenDocumentTab` creates tabs with ids of the
form `gallery:doc:{seq}`, titled `Gallery document`, rooted at
`DocumentTabsDemo`. `CloseDocumentTab`, `ReorderDocumentTab`,
and `SelectDocumentTab` act on that gallery workspace, as does
`SwitchTab`, which selects a tab by id. Gallery navigation does
not change the items document-tab behavior.

### Tests and fixture

The gallery tests live in `tests/gallery_*.rs`. The fixture
`fixtures/gallery/gallery_actions_sequence.json` is replayed by
`tests/gallery_fixture_replay.rs`, which fails if any gallery
event is not exercised.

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
