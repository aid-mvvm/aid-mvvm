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

Apple library sizes are listed in the macOS 13+ section. No
Android binary was built, so Android packaged sizes are not
reported.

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

Swift wrappers were generated on Linux and later compiled and
run on macOS; see the macOS 13+ section. Kotlin wrappers were
generated but not compiled in this check.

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

Result: passed.

The generated Swift/UniFFI bindings for samples/sample-client-core were
built, compiled, and run on an Apple silicon Mac running macOS 27.2.1
(build 26B131, arm64). Only the Xcode Command Line Tools were installed,
not full Xcode, so xcodebuild and XCTest were not used. The bindings were
compiled directly with swiftc.

Versions:

- macOS 27.2.1 (build 26B131), arm64
- Apple Swift 6.4.2 (swiftlang-6.4.2.1.9 clang-2100.4.1.1), Command Line
  Tools, MacOSX SDK 27.2
- rustc 1.100.1 (20ddd0171 2026-11-25), the version pinned by
  rust-toolchain.toml, host aarch64-apple-darwin
- Python 3.13.18 for compare_conformance.py
- bash 3.2.57, the macOS system bash

Repeatable check:

    bash samples/sample-client-core/scripts/check-swift-conformance.sh [--out-dir <dir>]

The script builds the debug library, generates the bindings with
scripts/generate-bindings.sh, compiles the three generated Swift sources
together with scripts/replay_swift.swift, replays each fixture in
fixtures/conformance/ through replay_golden and through the Swift replay
binary, and compares each golden fixture, the native recording, and the
Swift recording with scripts/compare_conformance.py. If swiftc is not
installed, it prints a skip message and exits 0. Setting SWIFT_TARGET
passes -target to swiftc.

Compilation notes:

- The generated *.modulemap files have no trailing newline. They are
  joined into one module.modulemap with a newline after each file;
  joining them directly makes the FFI modules unavailable.
- replay_swift.swift is copied to main.swift before compiling, because
  swiftc allows top-level statements only in main.swift when several
  files are compiled together.
- The generated error enums keep their Rust variant names, such as
  SampleError.EmptyItemId, so the harness matches those names.

Commands and results:

    bash samples/sample-client-core/scripts/check-swift-conformance.sh --out-dir <dir>
    ok: 2 recording(s) match .../api_response_and_stale_effect_sequence.json
    ok: 2 recording(s) match .../load_select_navigate_sequence.json
    ok: Swift conformance matches native Rust for 2 fixture(s)

    SWIFT_TARGET=arm64-apple-macosx13.0 bash samples/sample-client-core/scripts/check-swift-conformance.sh --out-dir <dir>
    ok: Swift conformance matches native Rust for 2 fixture(s)

Both fixtures passed in both runs. The Swift recordings were identical to
the native Rust recordings, including state, effects, cancelled effects,
navigation, ignored, queued, and the empty_item_id error record. The
second run compiled the Swift code with a macOS 13.0 deployment target,
and the resulting binary records minos 13.0. The native library records
minos 11.0.

Apple artifact sizes, in bytes from ls -l:

| Artifact | Build | Bytes |
| --- | --- | --- |
| libsample_client_core.dylib | debug | 2542024 |
| libsample_client_core.dylib | release | 1033184 |
| libsample_client_core.dylib | release, strip -x | 753288 |
| replay_swift (generated bindings plus harness) | debug library, host target | 938752 |
| replay_swift (generated bindings plus harness) | debug library, macOS 13.0 target | 938720 |
| replay_swift (generated bindings plus harness) | release library, -O, macOS 13.0 target | 557240 |

The generated Swift sources on macOS have the same sizes as on Linux:
sample_client_core.swift 70403, aid_mvvm_core.swift 36615, and
aid_mvvm_router.swift 50946.

tests/swift/swift_check_stays_out_of_linux_verify_test.py checks that
Linux verification does not call the Swift check, that the script parses
with bash, and that the script skips cleanly when swiftc is missing.
scripts/verify.sh does not run the Swift check, and no workflow changed.

Limits: the check ran on macOS 27.2.1, not on a Mac running macOS 13
itself. The macOS 13.0 deployment target shows that the Swift code and
library can be built for macOS 13, but runtime behavior on macOS 13 was
not measured. XCTest and Xcode project integration were not checked,
and neither was iOS. The conformance sequences are sequential, so queued
dispatch from another thread was not exercised through Swift.
