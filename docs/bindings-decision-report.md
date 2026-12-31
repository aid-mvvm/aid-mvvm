# Bindings decision report

## Scope

This report records an early cross-binding conformance check for
samples/sample-client-core and the measurements used to decide how
native UniFFI bindings and WASM/TypeScript bindings should be
packaged. The check replays golden JSON sequences through native
Rust, generated UniFFI Python bindings, and generated WASM bindings
running in Node.js.

## Conformance check

The sequences reuse the core golden format (schema_version 1, name,
description, initial_state, initial_navigation, and steps with
label, input, and expected). They add one top-level field, config,
because SampleApp is constructed from SampleConfig and the initial
state comes from that config.

Two fixtures live in
samples/sample-client-core/fixtures/conformance/:

- load_select_navigate_sequence.json: load items (effect), apply
  the effect result (state update), select an item (effect), push
  settings (navigation), reject an empty item id (error), and
  close.
- api_response_and_stale_effect_sequence.json: load through an
  API response, ignore a stale effect result, present and dismiss
  a modal, push settings, and pop.

Recorded outcomes include state, effects, cancelled_effects when
non-empty, navigation, ignored, queued, and error when the call
fails.

samples/sample-client-core/scripts/check-conformance.sh replays
each fixture through:

- native Rust: cargo run --bin replay_golden
- generated Python UniFFI bindings: scripts/replay_python.py
- generated WASM/TypeScript bindings in Node.js:
  scripts/replay_wasm.cjs

scripts/compare_conformance.py compares each recording with the
golden fixture and fails on any difference in state, effects,
navigation, cancelled effects, ignored, queued, or error.

tests/conformance/divergence_is_detected_test.py proves that a
changed state, effect, or navigation value is detected, and that
identical recordings match.

scripts/verify.d/sample-client-core.sh runs this check, so
scripts/verify.sh runs it.

## What runs on GitHub-hosted ubuntu-latest

Native Rust replay, Python UniFFI replay, and Node.js WASM replay
run there, because the existing verification already builds the
native library, generates bindings, builds WASM, and runs
Node.js. Python 3 is already required by scripts/verify.sh.

Swift and Kotlin bindings are generated on Linux, but they are
not compiled or executed there because swiftc and kotlinc are not
part of that check. No workflow change was made.

## Binary size

Measured on Linux x86_64 with rustc 1.100.1. Sizes are bytes
from ls -l.

| Artifact | Command | Bytes |
| --- | --- | --- |
| Native debug cdylib libsample_client_core.so | cargo build --manifest-path samples/sample-client-core/Cargo.toml --lib --locked | 14572120 |
| Native release cdylib libsample_client_core.so | cargo build --manifest-path samples/sample-client-core/Cargo.toml --lib --release --locked | 1178232 |
| Native release cdylib after strip | strip -o <output> <release cdylib> | 823472 |
| Release wasm32 module before wasm-bindgen | samples/sample-client-core/scripts/build-wasm-bindings.sh --target nodejs | 1015827 |
| wasm-bindgen output sample_client_core_bg.wasm | same build script | 465220 |
| sample_client_core.js | same build script | 19579 |
| sample_client_core.d.ts | same build script | 6318 |
| sample_client_core_bg.wasm.d.ts | same build script | 1544 |
| snippets helper inline0.js | same build script | 79 |

Generated source bindings, not runtime binaries:

- Swift sources total: sample_client_core.swift 70403,
  aid_mvvm_core.swift 36615, aid_mvvm_router.swift 50946, plus
  FFI headers.
- Kotlin sources: sample_client_core.kt 111444,
  aid_mvvm_core.kt 55487, aid_mvvm_router.kt 79495.
- Python sources: sample_client_core.py 97049,
  aid_mvvm_core.py 38139, aid_mvvm_router.py 67181.

The Python bindings load the native cdylib, so their runtime
size is the native library plus these sources.

No Apple or Android binary was built, so those packaged sizes
are not reported.

## Build steps

Native library:

    cargo build --manifest-path samples/sample-client-core/Cargo.toml --lib --locked

UniFFI bindings:

    samples/sample-client-core/scripts/generate-bindings.sh --out-dir <dir>

This now writes swift/, kotlin/, and python/.

WASM:

    samples/sample-client-core/scripts/build-wasm-bindings.sh --out-dir <dir> --target nodejs

Conformance:

    scripts/verify.sh

or:

    samples/sample-client-core/scripts/check-conformance.sh <generated-dir> <wasm-dir>

## Threading

The core store serializes dispatch with a mutex. A call that
arrives while another dispatch is in progress is queued and
returns queued true, with empty effects and the snapshot at the
moment it was queued. This covers same-thread re-entrant calls
from observers and calls from another thread.

The conformance sequences are sequential, so every recorded
outcome has queued false. They check that the flag is present
and equal across bindings, but they do not exercise concurrent
dispatch.

WASM runs on the JavaScript thread. Observer callbacks can
re-enter dispatch, and that path returns queued true.

UniFFI exposes SampleApp methods that can be called from
platform threads; the mutex protects the store.

## Error mapping

Native Rust returns Result<AppDispatchOutcome, SampleError>.

UniFFI maps SampleError to a thrown error. In Python the
variants are subclasses such as SampleError.EmptyItemId, and
payload fields are attributes such as message or source.

WASM throws a plain object tagged with kind, for example
{ kind: "empty_item_id" }.

The conformance recordings normalize both forms to the golden
error record { kind: "reducer", error: <SampleError> }.

Invalid WASM binding input throws
{ kind: "invalid_argument", message }.

## Wrapper ergonomics

Python UniFFI bindings use classes and subclasses, keyword
constructors, and exceptions. Generated records are dataclasses,
but their fields are stored in __dict__.

The generated Python modules use relative imports, so they must
be imported as a package, and the native library must sit next
to the generated Python files.

WASM bindings use plain objects, camelCase methods such as
submitEffectResult and navigationState, and thrown objects.
Optional Rust fields that are None arrive as undefined, so JSON
output must restore null to match the native serde shape.

Swift and Kotlin wrappers were generated but not compiled in
this check.

## Recommended core changes

No core behavior change is required for the sequential
conformance results: native Rust, Python UniFFI, and WASM
returned equivalent state, effects, navigation, ignored flags,
errors, and queued flags.

The queued flag's cross-thread behavior does not need a
further core change for this check. The store already queues a
call that arrives while another dispatch holds the mutex,
including a call from another thread, and returns queued true
to that caller.

A later check should replay a concurrent or re-entrant
sequence if wrappers need to promise observer delivery order
across threads. That is a test gap, not a required core change.

Keep config outside the original golden schema only as an extra
field on sample sequences, or document it as part of the sample
conformance format.

## Proposed extension points for a reusable <prefix>-client-core standard

- A config record validated before the app is created.
- Concrete state, event, effect, route, and error enums owned
  by the app crate.
- A generic-free facade with the same method set on UniFFI and
  WASM: constructor, config, snapshot, navigation state, active
  effect ids, dispatch, submit effect result, submit API
  response, observers, and close.
- Golden sequences in the schema_version 1 format, plus config
  when construction needs it.
- One replay adapter per binding that writes the same recorded
  JSON.
- A shared comparator that fails on any difference in state,
  effects, or navigation.
- A divergence test that mutates state, effects, and
  navigation.
- A verify hook that runs every binding available on the Linux
  CI host and documents the rest.

## macOS 13+

Generated Swift/UniFFI bindings were not built or run on macOS
for this report. No macOS result was measured, so this report
does not claim that the Swift bindings build or run on macOS
13+.

To verify, use a Mac running macOS 13 or later with Xcode and
a Swift compiler:

1. Build the native library for the Mac target.
2. Generate Swift bindings with
   samples/sample-client-core/scripts/generate-bindings.sh.
3. Compile the generated Swift sources against the library and
   headers.
4. Replay the same conformance fixtures through the Swift
   bindings and compare the recordings with the golden fixtures.
5. Record the macOS version, Swift version, and artifact sizes.
