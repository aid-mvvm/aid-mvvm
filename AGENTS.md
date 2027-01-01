# Agents working on aid-mvvm

aid-mvvm is a cross-platform architecture and routing system with a shared Rust core and thin native layers.
The framework crates stay generic: application-specific state, routes, and behavior belong in a client-core crate, not in the framework.

Related reading: [client-core standard](docs/client-core.md), [Contributing](docs/CONTRIBUTING.md), and [editor rules](.cursorrules).

## Repository map

| Path | Purpose |
| --- | --- |
| [crates/aid-mvvm-core/](crates/aid-mvvm-core/) | Pure reducers, store, effects, and API request/response types. |
| [crates/aid-mvvm-router/](crates/aid-mvvm-router/) | Route enums, navigation, deep links, coordinators, guards, and document tabs. |
| [samples/sample-client-core/](samples/sample-client-core/) | Standalone reference client-core outside the root Cargo workspace. |
| [samples/sample-client-core/src/features/items/](samples/sample-client-core/src/features/items/) | Reference for the per-feature layout; some older sample code is organized by layer. |
| [packages/react/](packages/react/) and [packages/next/](packages/next/) | React and Next.js adapters for WASM bindings. |
| [scripts/](scripts/) | Verification, golden updates, and release scripts. |
| [scripts/verify.d/](scripts/verify.d/) | Verification extensions run by the full verification command. |
| [spikes/bindings/](spikes/bindings/) | Bindings experiments, reported in [docs/bindings-decision-report.md](docs/bindings-decision-report.md). |
| [docs/](docs/) | Client-core standard, contributing guide, conformance fixtures, and releasing. |
| [.github/workflows/](.github/workflows/) | CI. |

Both framework crates and the sample forbid unsafe code; see [Cargo.toml](Cargo.toml) and [samples/sample-client-core/Cargo.toml](samples/sample-client-core/Cargo.toml).

## Architecture

- Pure reducer view models: reducers are pure and synchronous. A reducer takes current state and one event and returns the next state and effects, or a typed error. No I/O, timers, or threads in the core; time and platform capabilities arrive as event data.
- Platform-executed effects: platforms execute effects and return result events with the effect ID. Platforms cancel effects listed as `cancelled_effects`, including when a screen closes. The store ignores stale results for inactive or cancelled effects (`ignored: true`). See the [effect contract](docs/client-core.md#effect-contract).
- Byte-only API transport: Rust builds `ApiRequest` and parses the response with `ResponseParser`; platforms only transport bytes and attach credentials from platform secure storage. See [configuration and secrets](docs/client-core.md#configuration-and-secrets).
- Routes and navigation: routes are Rust enums implementing the router `Route` trait, with serializable paths and parameters for deep links. Navigation is state carried in snapshots. Use exhaustive matches without wildcard arms. See [navigation as state](docs/client-core.md#navigation-as-state) and [registering view models and route enums](docs/client-core.md#registering-view-models-and-route-enums).
- Thin native layers: native and web views only render snapshots, render the router's navigation state, send user events (including back navigation) to the core, and execute effects.

## Adding a feature

The standard files live under `src/features/<feature>/` in the client-core crate; see [per-feature layout and naming](docs/client-core.md#per-feature-layout-and-naming).

1. Define state, events, and effects in `state.rs`, `event.rs`, and `effect.rs`, with typed errors and distinct ID types where identity matters.
2. Implement the pure reducer in `reducer.rs`, including cancellation behavior for effects.
3. Define routes in `routes.rs`, and add `coordinator.rs` when the feature owns navigation coordination, guards, or deep-link mapping. See [coordinators, guards, and deep links](docs/client-core.md#coordinators-guards-and-deep-links).
4. Export the feature from `mod.rs` and compose it into the app-level state, events, and routes. Update every caller of a changed shared type.
5. Add tests in separate files: `src/features/<feature>/tests/reducer.rs` and `src/features/<feature>/tests/sequences.rs`, plus public integration tests in `tests/<feature>_conformance.rs`. Name tests for the condition and expected outcome, for example `closing_screen_cancels_pending_effects`, and keep ticket keys out of test names. Cover success, errors, cancellation, and stale results.
6. Fixtures: add or update conformance scenarios in `fixtures/<feature>/` as described in [conformance fixtures](docs/conformance-fixtures.md). Change golden fixtures only for intentional behavior changes and only through [scripts/update-goldens.sh](scripts/update-goldens.sh) (optional argument `core`, `router`, or `items`; no argument updates all). Review the resulting diff. Never hand-edit golden fixtures.
7. Run conformance checks with the full verification command, and update affected platform repositories' copies of the fixtures. See [consuming fixtures in platform repositories](docs/conformance-fixtures.md#consuming-fixtures-in-platform-repositories).
8. If the binding surface changed, update both UniFFI and WASM facades in `src/bindings/` and keep their methods identical. Regenerate bindings into the ignored default output:

   ```
   samples/sample-client-core/scripts/generate-bindings.sh --out-dir samples/sample-client-core/generated
   samples/sample-client-core/scripts/build-wasm-bindings.sh --out-dir samples/sample-client-core/generated/wasm --target nodejs
   ```

   See [binding generation](docs/client-core.md#binding-generation). Application client-core crates have their own scripts.
9. Update thin platform views in the relevant platform repository, and update docs if behavior changed.
10. Run [scripts/verify.sh](scripts/verify.sh) before opening the pull request.

## Verification

The single verification command is [scripts/verify.sh](scripts/verify.sh). See [verification](README.md#verification).

It checks formatting, Clippy, tests, WASM, the binding feature matrix, and the extensions in [scripts/verify.d/](scripts/verify.d/) (sample client-core tests, binding generation, conformance, React, Next.js, and source release). It never rewrites files, lockfiles, or golden fixtures.

The full verification command is:

```bash
scripts/verify.sh
```

Targeted checks are for iteration; the full command still runs before a pull request.

Check one framework crate, aid-mvvm-core or aid-mvvm-router; this runs format, Clippy, tests, and the WASM check for that crate and skips the binding feature matrix:

```bash
scripts/verify.sh --fast -p aid-mvvm-core
```

Check formatting:

```bash
cargo fmt --all --check
```

Run the router golden sequence tests:

```bash
cargo test -p aid-mvvm-router --locked --test golden_sequences
```

Run the sample client-core conformance tests:

```bash
cargo test --manifest-path samples/sample-client-core/Cargo.toml --locked --test items_conformance
```

Run the sample, bindings, and conformance checks:

```bash
scripts/verify.d/sample-client-core.sh
```

## Binding surface

Keep the public UniFFI and WASM binding surface small. Framework crates `aid-mvvm-core` and `aid-mvvm-router` keep `uniffi` and `wasm` optional and off by default; default builds have no binding dependencies. Exported types are concrete, owned, and lifetime-free: records, enums, strings, lists, and optional values. Generic types, generic exported functions, and plain trait objects cannot cross the bindings. Avoid custom procedural macros and deeply nested generics. UniFFI and WASM facades expose the same methods. Each app ships one Rust binary from its own client-core; platform libraries wrap app-generated bindings. See [binding type shapes](docs/client-core.md#binding-type-shapes), [binding features](docs/client-core.md#binding-features), and [platform limits](docs/client-core.md#platform-limits).

## Files not to commit

- Generated UniFFI and WASM bindings under `samples/sample-client-core/generated/`. Edit the Rust source and regenerate bindings instead.
- Build outputs and installed dependencies: `target/`, `samples/sample-client-core/target/`, `packages/react/node_modules/`, `packages/next/node_modules/`, `packages/react/dist/`, and `packages/next/dist/`.
- `.DS_Store` and coding-agent scratch files.
- Secrets, tokens, passwords, API keys, signing keys, `.env` files, or private application code and data. This is a public repository.

The ignored paths are listed in [.gitignore](.gitignore). [Cargo.lock](Cargo.lock) and the other committed lockfiles should not be changed unintentionally.

## Contribution workflow

One approved ticket, one branch, and one focused pull request in one repository. Obtain an approved ticket before starting; see [getting a Jira ticket](docs/CONTRIBUTING.md#getting-a-jira-ticket). Create a branch from latest `main` following [branch names](docs/CONTRIBUTING.md#branch-names); the description uses letters, digits, and hyphens. Write commit messages and the pull request title following the [commit messages](docs/CONTRIBUTING.md#commit-messages) and overall [conventions](docs/CONTRIBUTING.md#conventions) guidance. Changes spanning several repositories get a separate ticket and pull request per repository. Open the pull request for maintainer review as described in [pull requests](docs/CONTRIBUTING.md#pull-requests), including verification commands and output. Never push directly to `main`, merge your own pull request, amend shared commits, or force-push. If `main` has moved and the branch conflicts, merge `main` into the branch.

## Platforms

- [aid-ios](https://github.com/aid-mvvm/aid-ios/blob/main/README.md) — SwiftUI wrapper for iOS 16 or later and macOS 13 or later.
- [aid-android](https://github.com/aid-mvvm/aid-android/blob/main/README.md) — Kotlin library for Android.
- [aid-desktop](https://github.com/aid-mvvm/aid-desktop/blob/main/README.md) — native macOS 13 or later SwiftUI desktop layer.
- Web: [React](packages/react/README.md) and [Next.js](packages/next/README.md).

Read the relevant platform repository's README before changing that platform.

