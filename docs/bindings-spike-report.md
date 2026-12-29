# AID-MVVM Bindings Spike Report (UniFFI & wasm-bindgen)

## Summary

This spike validates generating **Swift**, **Kotlin**, and **TypeScript/WASM** bindings from a single Rust `cdylib` crate (`spikes/bindings`, package `aid-mvvm-bindings-spike`) that depends on `aid-mvvm-core` and `aid-mvvm-router`.

The core conclusion is straightforward:

1. **Keep `aid-mvvm-core` and `aid-mvvm-router` pure, generic, and FFI-free** (no `uniffi` or `wasm-bindgen` dependencies).
2. **Each app crate compiles as one `cdylib`** that defines concrete `State`, `Event`, `Effect`, `Route`, and `Error` types, monomorphizes the core/router traits internally, and exports a **strictly generic-free** FFI facade.
3. **Use UniFFI proc-macros on native targets and `serde` + `tsify::Ts` on `wasm32`** so one set of concrete Rust types produces idiomatic Swift, Kotlin, and TypeScript definitions without duplicating domain models.

## Toolchain & Verification Matrix

| Component | Version / Target | Verification performed |
| --- | --- | --- |
| Rust / Cargo | `1.100.1` (edition 2024) | `scripts/verify.sh` (`fmt`, `clippy -D warnings`, `test`, `wasm-check`) |
| UniFFI | `uniffi 0.33.0`, `uniffi_bindgen 0.33.0` | Automated Swift (`.swift`) and Kotlin (`.kt`) binding generation in `spikes/bindings/tests/uniffi_binding_generation.rs` + source inspection |
| WASM / TypeScript | `wasm-bindgen 0.2.131`, `serde-wasm-bindgen 0.6.5`, `tsify 0.5.8` | `cargo build --target wasm32-unknown-unknown`, `wasm-bindgen --target nodejs --typescript`, `.d.ts` inspection, and live Node.js `v26.15.1` execution |
| Workspace lints | `unsafe_code = "forbid"`, clippy `unwrap_used` / `expect_used` / `panic` deny | Passed on both native and `wasm32-unknown-unknown` |

*Note: Swift and Kotlin compilers are not installed on the Linux build host, so Swift and Kotlin outputs were verified by generation and source inspection rather than native compilation; native compilation belongs in the platform repos (`aid-ios`, `aid-android`, `aid-desktop`).*

## Probe Results

| Shape | UniFFI (Swift & Kotlin) | `wasm-bindgen` + `tsify` (TypeScript) | Notes & Awkwardness |
| --- | --- | --- | --- |
| **Concrete records** (`struct`) | Works via `#[derive(uniffi::Record)]` -> Swift `public struct: Equatable, Hashable, Sendable`, Kotlin `data class` | Works via `#[derive(Serialize, Deserialize, Tsify)]` -> TypeScript `export interface` | Direct `#[wasm_bindgen]` on a struct with `pub String` fails (`the trait bound 'String: Copy' is not satisfied`). Use `serde` + `tsify` for value types. Kotlin emits mutable `var` properties and `kotlin.UInt` for `u32`. |
| **Concrete enums** (unit + named-field variants) | Works via `#[derive(uniffi::Enum)]` -> Swift `public enum`, Kotlin `sealed class` | Works via `Tsify` + `#[serde(tag = "kind", rename_all = "snake_case")]` -> TypeScript discriminated union | Direct `#[wasm_bindgen]` on named-field enums fails (`error: enum variants cannot have named fields`). Tagged serde enums produce clean, exhaustive TS unions. |
| **Typed errors** (`Result<T, E>`) | Works via `#[derive(uniffi::Error)]` -> Swift `enum SpikeError: Swift.Error`, Kotlin `sealed class SpikeException: kotlin.Exception()` | Throws untyped JS exception (`Result<T, JsValue>`); error type is absent from `.d.ts` return signature | UniFFI renames `*Error` to `*Exception` in Kotlin. Swift error cases stay PascalCase (`case EmptyItemId`) unlike regular enums. Default Swift/Kotlin messages do not reuse `thiserror` `Display` text unless explicitly exported. For exhaustive TS error handling, return a tagged result union or wrap throws in a thin TS adapter. |
| **Callback interfaces** | Works via `#[uniffi::export(callback_interface)]` (`Send + Sync`) -> Swift `public protocol StateObserver: AnyObject, Sendable`, Kotlin `public interface StateObserver` | Works via `js_sys::Function` invoked with `Ts::from_rust` | In `.d.ts`, `js_sys::Function` renders as untyped `callback: Function`. Provide a thin typed TypeScript wrapper (or `typescript_custom_section`) in the web adapter. |
| **Lists & optionals** (`Vec<T>`, `Option<T>`) | Native `[T]` / `T?` (Swift) and `List<T>` / `T?` (Kotlin) | Native `T[]` and `T \| undefined` (TypeScript) | Prefer `Vec<KeyValue>` over `HashMap<String, String>` in snapshots and conformance payloads to guarantee deterministic ordering. |
| **Generic types / functions** (`struct Box<T>`, `fn f<T>`) | **Rejected at compile time**: `error[E0425]: cannot find type 'T' in this scope` and `error[E0107]: missing generics for struct` | **Rejected at compile time**: `error: can't #[wasm_bindgen] functions with lifetime or type parameters` | Exported FFI types and functions must be 100% concrete (monomorphized in the app crate). |
| **Plain trait objects** (`Box<dyn Trait>`) | **Rejected at compile time**: `(dyn PlainTrait + 'static): Lift<UniFfiTag> is not satisfied` | **Rejected at compile time**: `Box<(dyn PlainWasmTrait + 'static)>: FromWasmAbi is not satisfied` | Only traits explicitly annotated as UniFFI callback interfaces can cross native FFI; never expose generic or plain `dyn` trait objects at the boundary. |

### Additional Implementation Findings

- **`tsify 0.5.8` deprecation**: `#[tsify(into_wasm_abi, from_wasm_abi)]` is deprecated in `tsify 0.5.8` because it can leak memory on conversion. Use `tsify::Ts::from_rust(&value)` and `Ts::to_rust(&js_value)` in explicit `#[cfg(target_arch = "wasm32")]` methods instead (as implemented in `spikes/bindings/src/lib.rs`).
- **Workspace lints**: `unsafe_code = "forbid"` and clippy's `unwrap_used` / `expect_used` / `panic` denies all pass cleanly on both native (`uniffi 0.33.0`) and `wasm32-unknown-unknown` (`wasm-bindgen 0.2.131`).
- **Integer widths**: Prefer `i32` or `u32` for revisions and counts; avoid `u64`/`i64` on the web boundary unless `bigint` is explicitly desired in TypeScript.

## Single-`cdylib` App Crate Pattern

`spikes/bindings` demonstrates how a downstream app crate consumes `aid-mvvm-core` and `aid-mvvm-router` and generates all platform bindings from **one Rust binary**:

```text
aid-mvvm-core (pure Rust, generic, rlib)
aid-mvvm-router (pure Rust, generic, rlib)
        ▲
        │ depends on
        │
my-app-core (crate-type = ["cdylib", "rlib"])
  ├── Concrete State / Event / Effect / Route / Error types
  ├── Monomorphized reducer & router wiring using core + router
  ├── #[cfg(not(target_arch = "wasm32"))] UniFFI facade -> Swift & Kotlin via uniffi-bindgen
  └── #[cfg(target_arch = "wasm32")] wasm-bindgen + tsify facade -> TypeScript/WASM via wasm-bindgen
```

This avoids cross-crate UniFFI type registration complexity for generic framework types while keeping the framework crates clean and reusable.

## Recommended Shapes for Core Domain Types

All four boundary types should be **owned, concrete, generic-free, lifetime-free** Rust types deriving `Clone, Debug, PartialEq, Eq, Serialize, Deserialize`, with conditional `uniffi::*` (non-wasm32) and `tsify::Tsify` (wasm32) derives:

- **`state` (`Snapshot`)**: Concrete `struct` composed of scalars (`String`, `bool`, `i32`/`u32`), `Option<T>`, `Vec<T>`, and nested concrete records/enums. Use `Vec<KeyValue>` instead of unordered maps when snapshots are compared or serialized in tests.
- **`event`**: Concrete `enum` with unit and named-field variants tagged with `#[serde(tag = "kind", rename_all = "snake_case")]`.
- **`effect`**: Concrete `enum` describing pure, data-only commands executed by the platform layer (no closures, futures, or trait objects). Platform hosts execute an effect and feed results back as a follow-up `Event`.
- **`route`**: Concrete `enum` with unit and named-field variants (path segments and query parameters as owned scalars/optionals), paired with pure deterministic parse/format functions returning a typed error.

## Constraints for Downstream Tickets

### AID-72 (`aid-mvvm-core`)

- Keep `aid-mvvm-core` **completely free of `uniffi` and `wasm-bindgen`** dependencies.
- Keep core traits and reducer APIs generic over `State`, `Event`, `Effect`, and `Error` with owned value bounds (`Clone + Debug + PartialEq`) and no borrowed lifetimes or trait objects in state/event/effect values.
- Keep reducer transitions pure and deterministic (no panics, no `unwrap`/`expect`, `unsafe_code = "forbid"`), returning `Result<Transition<State, Effect>, Error>` (or equivalent) so app crates can expose results directly across FFI.

### AID-73 (`aid-mvvm-router`)

- Keep `aid-mvvm-router` **completely free of `uniffi` and `wasm-bindgen`** dependencies.
- Keep router state and navigation commands generic over `Route: Clone + PartialEq + Eq` using simple owned structures (e.g. `stack: Vec<R>`, `modal: Option<R>`, and a concrete-friendly command enum like `Push(R)`, `Pop`, `Replace(R)`, `Reset(Vec<R>)`, `PresentModal(R)`, `DismissModal`).
- Provide pure, error-returning operations (e.g. `CannotPopRoot`) so app crates can wrap or mirror router state in concrete UniFFI/WASM records without leaking generics onto the exported surface.

### AID-74 (Conformance & Platform Binding Layers)

- Keep every exported FFI surface **free of generics and plain trait objects**; only app-defined concrete types and explicit UniFFI callback interfaces cross the boundary.
- Standardize JSON conformance fixtures and WASM serialization on `#[serde(tag = "kind", rename_all = "snake_case")]` so Rust, Swift, Kotlin, and TypeScript share one schema.
- Account for platform binding quirks in thin native adapters:
  - **Swift**: handle PascalCase error cases and map `StateObserver` (`AnyObject, Sendable`) updates onto `@MainActor` for SwiftUI.
  - **Kotlin**: expect `*Exception` naming for UniFFI errors, treat generated `var` record fields as immutable snapshots, and close/dispose `SpikeApp` handles cleanly.
  - **Web / TypeScript**: wrap untyped `Function` observer registration and thrown JS exceptions in a small typed TypeScript facade.
- **CI**: `scripts/verify.sh` already validates `fmt`, `clippy`, workspace tests (including UniFFI Swift/Kotlin generation), and `wasm32-unknown-unknown` checking; no `.github/workflows/rust-ci.yml` changes are required for this spike.
