# aid-mvvm

A Rust workspace providing library crates for the aid-mvvm framework.

## Workspace

This is a virtual workspace with two library crates:

- `crates/aid-mvvm-core` — `aid-mvvm-core`, the core library crate.
- `crates/aid-mvvm-router` — `aid-mvvm-router`, the router library crate.

`aid-mvvm-router` also provides a generic dynamic document tab
workspace, separate from the fixed tab sections used by `SwitchTab`.
See [`docs/client-core.md`](docs/client-core.md).

The framework provides only library crates. Each app ships one Rust binary
from its own client-core crate.

Platform packages include `packages/react` (`@aid-mvvm/react`), a
TypeScript package wrapping app-generated WASM bindings. See
`packages/react/README.md`. Platform packages also include
`packages/next` (`@aid-mvvm/next`), the Next.js App Router adapter built
on `@aid-mvvm/react`. See `packages/next/README.md`.

Navigation transitions for React and Next.js are documented in the platform
package READMEs: see [`packages/react/README.md`](packages/react/README.md)
for `NavigationTransitionBoundary` and [`packages/next/README.md`](packages/next/README.md)
for `AppRouterTransitionBoundary`.

Both `aid-mvvm-core` and `aid-mvvm-router` have optional Cargo features,
both off by default: `uniffi` for native bindings, and `wasm` for `tsify`
and `wasm-bindgen` bindings on `wasm32`.

## Verification

Run the full verification suite:

```bash
scripts/verify.sh
```

Check one crate locally:

```bash
scripts/verify.sh --fast -p aid-mvvm-core
```

The checks are:

- `cargo fmt --all --check`
- `cargo clippy --all-targets --locked --message-format=json -- -D warnings`
- `cargo test --locked --message-format=json`
- `cargo check --workspace --locked --target wasm32-unknown-unknown --message-format=json`
- In full mode only, the `aid-mvvm-core` and `aid-mvvm-router` binding feature matrix:
  - `core-default-deps`: `cargo tree -p aid-mvvm-core` (native and
    `wasm32-unknown-unknown`) must contain no `uniffi`, `tsify`, or
    `wasm-bindgen` dependencies by default.
  - `core-default-native`: `cargo clippy` and `cargo test` for
    `aid-mvvm-core` with default features.
  - `core-default-wasm`: `cargo clippy` for `aid-mvvm-core` with
    default features on `wasm32-unknown-unknown`.
  - `core-uniffi-native`: `cargo clippy` and `cargo test` for
    `aid-mvvm-core` with the `uniffi` feature.
  - `core-wasm-feature`: `cargo clippy` for `aid-mvvm-core` with the
    `wasm` feature on `wasm32-unknown-unknown`.
  - `router-default-deps`: `cargo tree -p aid-mvvm-router` (native and
    `wasm32-unknown-unknown`) must contain no `uniffi`, `tsify`, or
    `wasm-bindgen` dependencies by default.
  - `router-default-native`: `cargo clippy` and `cargo test` for
    `aid-mvvm-router` with default features.
  - `router-default-wasm`: `cargo clippy` for `aid-mvvm-router` with
    default features on `wasm32-unknown-unknown`.
  - `router-uniffi-native`: `cargo clippy` and `cargo test` for
    `aid-mvvm-router` with the `uniffi` feature.
  - `router-wasm-feature`: `cargo clippy` for `aid-mvvm-router` with the
    `wasm` feature on `wasm32-unknown-unknown`.

In fast mode, only the selected package is checked. The script never
rewrites files, updates lockfiles, or updates golden files.

Generated-file drift checks and platform conformance checks are
extension points under `scripts/verify.d/`. Executable scripts placed
there run in sorted order. Until later work adds them, those checks are
reported as skipped. The `scripts/verify.d/source-release.sh` extension
runs the source-release unit tests and fails if any are skipped.

CI runs the same script on GitHub-hosted `ubuntu-latest` for pull
requests and pushes to `main`.

### Apple CI

Apple CI (`.github/workflows/apple-ci.yml`) runs on GitHub-hosted Apple silicon
`macos-26` for pull requests and pushes to `main`. It builds the
framework crates for iOS device, iOS simulator, and macOS targets and
checks Swift binding generation from the sample client-core library.

### Kotlin CI

Kotlin CI (`.github/workflows/kotlin-ci.yml`) runs on GitHub-hosted
`ubuntu-latest` for pull requests and pushes to `main`. It generates
the Swift, Kotlin, and Python bindings from the sample client-core
and compiles all generated Kotlin packages (`aid_mvvm_core`,
`aid_mvvm_router`, and `sample_client_core`) with Kotlin 2.1.10.
The local command is:

```bash
JNA_JAR=<path> samples/sample-client-core/scripts/check-kotlin-bindings.sh --out-dir <dir>
```

It requires `kotlinc` on `PATH` (or `KOTLINC`) and a JNA jar.

### Verification output

The script runs from the repository root regardless of the
calling directory and sets `NO_COLOR=1` and `FORCE_COLOR=0`. It
runs checks in this order: fmt, clippy, test, wasm-check, then
(in full mode only) core-default-deps, core-default-native,
core-default-wasm, core-uniffi-native, core-wasm-feature,
router-default-deps, router-default-native, router-default-wasm,
router-uniffi-native, router-wasm-feature, then
`scripts/verify.d/`. CI runs the full command without `--fast`.

After each check it prints `[verify] <check>: <status>`, where
status is passed, failed, or skipped. A failed formatting check
also prints the rustfmt diff. If a Cargo check fails without
JSON diagnostics, the script prints that check's Cargo error
output.

Each check prints its `[verify] <check>: <status>` line as it
runs. Structured compiler and test diagnostics are collected
during the run and printed once, at the end, after all checks
including `scripts/verify.d/`, as one JSON object per line.
They are deduplicated and ordered across the whole run, so
the same diagnostic reported by multiple checks appears only
once. For example:

```json
{"level":"error","code":"E0308","message":"mismatched types","file":"crates/aid-mvvm-core/src/lib.rs","line":5,"col":23,"target_kind":"lib","notes":["expected `i32`, found `&i32`"],"suggestion_applicability":"MachineApplicable","locations":[{"file":"crates/aid-mvvm-core/src/lib.rs","line":5,"col":23,"end_line":5,"end_col":42,"label":"expected `i32`, found `&i32`"}],"tool":"rustc"}
```

The fields are:

- `level`: error or warning.
- `code`: compiler or lint code, such as `E0308` or
  `clippy::len_zero`, or `test_failed` for a failed test; null
  when unavailable.
- `message`: compiler message or the panic, assertion, or
  returned-error text of a failed test.
- `file`, `line`, `col`: the primary location; line and column
  are one-based, or null if unavailable.
- `target_kind`: Cargo target kind such as `lib`, `bin`, or
  `test`; `test-failure` for failed tests.
- `notes`: array of related labels or, for failed tests, the
  test name.
- `suggestion_applicability`: compiler suggestion
  applicability such as `MachineApplicable`, or null.
- `locations`: unique related locations, each with `file`,
  `line`, `col`, `end_line`, `end_col`, and `label`.
- `tool`: the tool that produced the diagnostic, currently
  `rustc`, `clippy`, or `test`.

Across the whole run, diagnostics are ordered as lib errors,
bin errors, test compilation errors, failing tests (and errors
from other target kinds), clippy diagnostics, then non-clippy
warnings. Identical diagnostics and duplicate locations within
a diagnostic are removed. When deduplicating, the `tool` field
is ignored and the first occurrence is kept, so a diagnostic
reported by multiple checks appears only once.

The command continues running the remaining checks after a
failure. It exits with 0 when every check passed or was
skipped, 1 when a check failed or the repository cannot be
opened or Python 3 is missing, and 2 for invalid arguments.

### Adding platform checks

Future TypeScript, Swift, and Kotlin checks, as well as
generated-file drift and platform conformance checks, will be
added as executable scripts in `scripts/verify.d/`. The same
`scripts/verify.sh` command will run them after the Rust
checks, in sorted filename order; numeric prefixes can define
the order. Each extension runs from the repository root and
inherits `NO_COLOR=1` and `FORCE_COLOR=0`.

The TypeScript verification extension is `scripts/verify.d/react.sh`:
it builds nodejs WASM bindings from `samples/sample-client-core`
into a temporary directory and runs `npm ci`, `npm run typecheck`,
`npm test`, and `npm run build` in `packages/react`.

- A TypeScript extension will run `tsc --noEmit --pretty
  false`, `eslint --format=json`, and `node --test
  --test-reporter=tap`, setting `tool` to `tsc`, `eslint`,
  and `node`, respectively.
- A Swift extension will read the structured test reports
  produced by Swift tests (for example, xUnit XML), and set
  `tool` to `swift`.
- A Kotlin extension will read the structured test reports
  produced by Gradle (JUnit XML), and set `tool` to `kotlin`.
- Generated-file drift checks will compare regenerated content
  in a temporary directory with the checked-in files and
  report differences without rewriting those files.

Each extension will convert its native output into the same
JSON diagnostic shape, one object per line, deduplicate and
order the results the same way, and use `target_kind`
`test-failure` for failed tests. It must preserve failures:
an extension exits nonzero if any of its checks fail, which
makes `scripts/verify.sh` print that extension's output and
mark it failed. Currently `scripts/verify.sh` prints only the
status line for a successful extension. Extensions must not
rewrite generated or golden files. Until these checks are
added, `scripts/verify.sh` reports `[verify] verify.d:
skipped`.

## Golden sequence fixtures

Golden fixtures are versioned JSON files (`schema_version: 1`) under
`crates/aid-mvvm-core/fixtures/golden/` and
`crates/aid-mvvm-router/fixtures/golden/`, including
`crates/aid-mvvm-router/fixtures/golden/tab_workspace_sequence.json`.
Each sequence records the
initial state and initial navigation, followed by steps containing an
input (an event, an effect result, or closing the screen) and the
expected outcome: state, effects, cancelled effects, navigation, the
`ignored` flag, and any typed error. Replay compares every step
against the reducer and store without modifying the fixture.

Normal verification (`scripts/verify.sh` and `cargo test`) only
compares golden files and never rewrites them. When intentional
behavior changes, explicitly regenerate the fixtures for both crates
with:

```bash
scripts/update-goldens.sh
```

Pass `core` or `router` to regenerate only that crate's fixtures, for example `scripts/update-goldens.sh router`.

## Conformance fixtures

[`docs/conformance-fixtures.md`](docs/conformance-fixtures.md) documents the shared schema version 1 fixture format and how native, Python, WASM, iOS, and Android runners replay the same fixtures without rewriting them.

## Client-core standard

[`docs/client-core.md`](docs/client-core.md) describes how an app creates its own
`<prefix>-client-core` repository: layout, the effect contract, binding generation,
versioning, verification, and a walkthrough based on `samples/sample-client-core`.

## Releases

Framework source releases are distributed through tagged GitHub
Releases. See [`docs/releasing.md`](docs/releasing.md) for what each
release contains and how to cut one.

## Contributing

We welcome contributions! Please see our [Contributing Guide](docs/CONTRIBUTING.md) for details on how to get started. Contributors using coding agents should also read [AGENTS.md](AGENTS.md).

## Generators

The `aid` CLI generates client-core crates and features
non-interactively; all arguments are supplied on the command line:

```sh
cargo run -p aid-cli -- new-client-core --name <prefix> --dir <target-directory> [--framework-tag <tag>] [--framework-path <path>]
cargo run -p aid-cli -- new-feature --name <feature_name> --dir <client-core-directory>
```

`new-client-core` creates a `<prefix>-client-core` crate. By
default the framework dependency is pinned to `v0.1.1`; pass
`--framework-path` to depend on a local framework checkout
instead. `new-feature` adds a feature to an existing
client-core directory.

Generation is deterministic: the same inputs produce identical
file contents in different directories. Generation refuses to
overwrite existing files and leaves the target directory
unchanged when it refuses.

## License

[MIT License](LICENSE)
