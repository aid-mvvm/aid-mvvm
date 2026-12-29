# AID-MVVM Bindings Spike Report (UniFFI & wasm-bindgen)

## Summary

This spike generates **Swift**, **Kotlin**, and **TypeScript/WASM** bindings from a single Rust
\`cdylib\` crate (\`spikes/bindings\`, package \`aid-mvvm-bindings-spike\`) that depends on
\`aid-mvvm-core\` and \`aid-mvvm-router\`. The committed spike crate only links those two crates;
a separate temporary probe, described below, tested passing concrete types owned by a framework
crate across the app crate's boundary.

1. **Keep the framework's default build free of binding dependencies.** Add optional,
   target-specific binding features to the framework crates and enable them from the app crate,
   so framework-owned concrete types can cross the boundary without duplicated definitions.
2. **Each app crate compiles as one \`cdylib\`** that defines its concrete state, events, effects,
   routes, and errors, instantiates the generic core and router internally, and exports a
   **generic-free** FFI facade.
3. **Use UniFFI proc-macros on native targets and \`serde\` + \`tsify::Ts\` on \`wasm32\`.**

## Toolchain & Verification Matrix

| Component | Version / Target | Verification performed |
| --- | --- | --- |
| Rust / Cargo | \`1.100.1\` (edition 2024) | \`scripts/verify.sh\`: native \`fmt\`, native \`clippy --all-targets\` with \`-D warnings\`, native tests, and \`cargo check\` for \`wasm32-unknown-unknown\`. The script does not run Clippy on \`wasm32\`. A separate \`cargo clippy -p aid-mvvm-bindings-spike --all-targets --locked --target wasm32-unknown-unknown -- -D warnings\` run passed. |
| UniFFI | \`uniffi 0.33.0\`, \`uniffi_bindgen 0.33.0\` | Automated Swift and Kotlin binding generation in \`spikes/bindings/tests/uniffi_binding_generation.rs\`, followed by inspection of the generated source. |
| WASM / TypeScript | \`wasm-bindgen 0.2.131\`, \`serde-wasm-bindgen 0.6.5\`, \`tsify 0.5.8\` | WASM build, \`wasm-bindgen --target nodejs --typescript\`, inspection of \`.d.ts\`, and execution in Node.js \`v26.15.1\`. The TypeScript declarations were not compiled with a TypeScript compiler. |
| Workspace lints | \`unsafe_code = "forbid"\`, Clippy \`unwrap_used\`, \`expect_used\`, \`panic\` denied | The spike inherits workspace lints. Native and separate \`wasm32\` Clippy runs passed. |

*Note: Swift and Kotlin compilers were not available on the Linux build host, so the generated
Swift and Kotlin bindings were not compiled. Native compilation belongs in the platform repos
(\`aid-ios\`, \`aid-android\`, \`aid-desktop\`).*

## Probe Results

Unsupported shapes were checked with temporary changes that were removed before committing.

| Shape | UniFFI (Swift & Kotlin) | \`wasm-bindgen\` + \`tsify\` (TypeScript) | Notes & Awkwardness |
| --- | --- | --- | --- |
| **Concrete records** (\`struct\`) | Works with \`#[derive(uniffi::Record)]\`: Swift \`public struct: Equatable, Hashable\` with a conditional \`Sendable\` extension; Kotlin \`data class\`. | Works with \`#[derive(Serialize, Deserialize, Tsify)]\`: TypeScript \`export interface\`. | Direct \`#[wasm_bindgen]\` on a struct with \`pub String\` fails (\`the trait bound String: Copy is not satisfied\`). Kotlin record properties are mutable \`var\` fields. |
| **Concrete enums** (unit + named-field variants) | Works with \`#[derive(uniffi::Enum)]\`: Swift \`public enum\`, Kotlin \`sealed class\`. | Works with \`Tsify\` + \`#[serde(tag = "kind", rename_all = "snake_case")]\`: TypeScript discriminated union. | Direct \`#[wasm_bindgen]\` on an enum with named fields fails (\`enum variants cannot have named fields\`). The separate framework probe also showed that an internally tagged unit variant must be sent as \`{ kind: "post" }\`; sending the plain string \`"post"\` failed to deserialize. |
| **Typed errors** (\`Result<T, E>\`) | Works with \`#[derive(uniffi::Error)]\`: Swift \`enum SpikeError: Swift.Error\`; Kotlin \`sealed class SpikeException: kotlin.Exception()\`. | A TypeScript \`SpikeError\` declaration is generated, but the exported functions return plain values in \`.d.ts\`, and failures are thrown. In Node.js, an unknown route threw \`{ kind: "unknown_route", path: "/unknown" }\`. | Kotlin renames \`SpikeError\` to \`SpikeException\`. Swift error cases remain PascalCase (\`case EmptyItemId\`), unlike regular enum cases. The generated messages did not use the Rust \`thiserror\` text: Swift returned \`String(reflecting: self)\`, and Kotlin's \`EmptyItemId\` message was empty. |
| **Callback interfaces** | Works with \`#[uniffi::export(callback_interface)]\` (\`Send + Sync\`): Swift \`public protocol StateObserver: AnyObject, Sendable\`; Kotlin \`public interface StateObserver\`. | Works with \`js_sys::Function\`; \`notify()\` converts the snapshot with \`tsify::Ts::from_rust\` and passes its JavaScript value to the callback. | In \`.d.ts\`, the callback is the untyped \`callback: Function\`. |
| **Lists & optionals** (\`Vec<T>\`, \`Option<T>\`) | Swift \`[T]\` and \`T?\`; Kotlin \`List<T>\` and \`T?\`. | TypeScript \`T[]\` and \`T \| undefined\`. A generated \`None\` arrived in Node.js as \`undefined\`. | In the separate probe, \`Vec<u8>\` became Swift \`Data\`, Kotlin \`ByteArray\`, and TypeScript \`number[]\`. \`HashMap<String, String>\` became a JavaScript \`Map\`, not a plain object. |
| **Generic types / functions** | Rejected for a generic record and a generic exported function: \`error[E0425]: cannot find type T in this scope\`; the record also produced \`error[E0107]: missing generics for struct\`. | A generic exported function failed with \`can't #[wasm_bindgen] functions with lifetime or type parameters\`. | Exported types and functions must be concrete. |
| **Plain trait objects** (\`Box<dyn Trait>\`) | Rejected: \`(dyn PlainTrait + 'static): Lift<UniFfiTag> is not satisfied\`. | Rejected: \`Box<(dyn PlainWasmTrait + 'static)>: FromWasmAbi is not satisfied\`. | Use an explicitly exported callback interface on native targets or a JavaScript function on the web. |

### Additional Implementation Findings

- **\`tsify 0.5.8\` deprecation**: the crate marks \`into_wasm_abi\` and \`from_wasm_abi\` as deprecated
  because they cause memory leaks. Snapshot returns, event dispatch, and observer notifications use
  \`tsify::Ts\`. Thrown errors are still serialized with \`serde_wasm_bindgen::to_value\`.
- **Observer reentrancy**: the store releases the snapshot lock before notifying observers, then
  copies the observer handles and releases the observer lock before calling them. An observer can
  register another observer or dispatch another event without deadlocking on these locks. An
  observer registered during a notification receives later notifications, including nested ones,
  but not the notification already in progress. Nested dispatch can still deliver a newer snapshot
  to one observer before other observers receive an earlier snapshot.
- **Workspace lints**: forbidding \`unsafe_code\` compiled successfully on both targets. The spike
  therefore inherits all workspace lints.
- **Integer widths**: the spike's \`u32\` revision became Swift \`UInt32\`, Kotlin \`UInt\`, and
  TypeScript \`number\`. In the separate probe, default \`tsify\` declarations mapped \`i32\`, \`u32\`,
  \`i64\`, and \`u64\` all to \`number\`. Small 64-bit values arrived as JavaScript numbers, but
  serializing \`i64::MAX\` and \`u64::MAX\` with the default settings threw an error stating that the
  value can't be represented as a JavaScript number. With
  \`#[tsify(large_number_types_as_bigints)]\`, both 64-bit types were declared as \`bigint\`, and the
  maximum values arrived exactly as BigInts.
- **Effect IDs**: prefer a string-backed effect ID or a record containing a string, which matches
  the string IDs used by this spike. Use 32-bit integers for bounded counters. If 64-bit values
  must cross the web boundary, use the BigInt setting or encode them as strings.
- Ordered \`Vec<KeyValue>\` pairs are recommended for headers and other named values because they
  preserve order and use the same list shape on every platform.

## Framework-Owned Concrete Types

A temporary workspace outside this repository contained a stand-in \`framework\` crate and separate
app crates. The framework defined an \`EffectId\` record, an \`ApiMethod\` enum, and an \`ApiRequest\`
record containing both, with an optional byte body. It also kept a generic \`GenericState<T>\`
without binding derives. The app crates built their own \`cdylib\` and WASM modules. None of this
probe changed \`crates/aid-mvvm-core\` or \`crates/aid-mvvm-router\`, and the probe is not committed.

| Approach | UniFFI (Swift & Kotlin) | WASM / TypeScript | Trade-off |
| --- | --- | --- | --- |
| **No binding support** (framework types derive only \`serde\`) | Failed to compile: \`ApiRequest: Lift<UniFfiTag>\` and \`EffectId\` equivalents were not satisfied. | Failed to compile: \`ApiRequest: Tsify\` was not satisfied, directly and when nested in an app record. Manually implementing \`tsify::Tsify\` for \`framework::EffectId\` in the app failed with the orphan-rule error \`E0117\`. | Serde alone does not produce typed bindings. |
| **Optional feature-gated derives in the framework** | Worked without extra app-side declarations. Library-based generation emitted separate framework Swift and Kotlin files alongside the app files; Kotlin imported the framework types. | Worked directly and nested, generating the original TypeScript names. Node.js round-tripped a request and an enclosing effect. | Requires \`uniffi\` as an optional native dependency, and both \`tsify\` and \`wasm-bindgen\` as optional WASM dependencies. Enabling \`tsify\` alone failed because its expansion refers to \`wasm_bindgen\`. Generating only the app crate with a crate filter succeeded but omitted the framework's Swift and Kotlin files. |
| **UniFFI remote types** (\`#[uniffi::remote(...)]\` in the app) | Worked and generated all types into the app's own files. Changing a field name in the duplicate declaration caused a compile error. | Did not provide a \`Tsify\` implementation, so the typed WASM export still failed. | Each app must repeat the framework definitions. With serde, the app could instead pass \`JsValue\`; that worked at runtime but generated \`request: any\` and returned \`any\`. |
| **UniFFI custom types** (remote conversion in the app) | Worked. Swift and Kotlin represented \`EffectId\` as a string alias and \`ApiRequest\` as an alias of an app-defined bridge record. | Did not provide a \`Tsify\` implementation. | Useful for simple wrappers, but records need another bridge record and conversion code. |
| **Mirroring in the app crate** | Worked with an app-owned \`MirrorRequest\` and \`From\` conversions. | Worked with the same mirror type; Node.js round-tripped a request. | Works for all platforms and leaves the framework completely independent, but every app duplicates definitions and conversions. |

With the framework features disabled, the stand-in framework built natively and for WASM, and its
only direct normal dependency was \`serde\`. With the features enabled, both targets compiled while
forbidding \`unsafe_code\`.

**Recommendation:** give \`aid-mvvm-core\` and \`aid-mvvm-router\` optional, disabled-by-default
binding features. The native feature enables only \`uniffi\`; the WASM feature enables \`tsify\` and
\`wasm-bindgen\`. Put conditional UniFFI and \`tsify\` derives only on concrete framework types that
cross the boundary, gate the UniFFI scaffolding the same way, and keep generic internal types as
plain Rust. Derive serde unconditionally on shared serializable data for golden fixtures and JSON.
App crates enable these features per target and embed the framework types in their own concrete
exports. Generate native bindings from the app's compiled library and include the generated
framework files with the app files. This keeps one definition for each framework type across all
three platforms. Use app-side mirroring only when a platform needs a deliberately different shape.
This is a recommendation for AID-72 and AID-73; this spike does not add those features to the real
framework crates.

## Single-\`cdylib\` App Crate Pattern

\`\`\`text
aid-mvvm-core (generic reducers; optional binding features off by default)
aid-mvvm-router (generic routing; optional binding features off by default)
        ▲
        │ depends on, enabling the features for the target
        │
my-app-core (crate-type = ["cdylib", "rlib"])
  ├── Concrete state / event / effect / route / error types
  ├── Concrete framework types embedded in those exports
  ├── #[cfg(not(target_arch = "wasm32"))] UniFFI facade -> Swift & Kotlin
  └── #[cfg(target_arch = "wasm32")] wasm-bindgen + tsify facade -> TypeScript/WASM
\`\`\`

The committed spike shows that one dependent app crate can produce all three sets of bindings.
Because it only links the current framework crates, it does not itself export their types; the
separate probe above covers that case.

## Recommended Shapes for Core Domain Types

Use owned, concrete, lifetime-free Rust types deriving \`Clone, Debug, PartialEq, Eq, Serialize,
Deserialize\`, with conditional \`uniffi::*\` (non-wasm32) and \`tsify::Tsify\` (wasm32) derives:

- **\`state\`**: a concrete record containing owned scalars, \`Option<T>\`, \`Vec<T>\`, and nested
  concrete records and enums. Include the current navigation state in the snapshot.
- **\`event\`**: a concrete enum with unit and named-field variants, serialized with
  \`#[serde(tag = "kind", rename_all = "snake_case")]\`. Include navigation events, effect results,
  and screen-close events.
- **\`effect\`**: a concrete enum of data-only work for the platform, such as transporting an API
  request or cancelling an effect. Every effect carries an effect ID. Do not include closures,
  futures, or trait objects.
- **\`route\`**: a concrete enum with unit and named-field variants, using owned parameters and the
  same tagged serialization.

## Constraints for Downstream Tickets

### AID-72: core view-model state, events, and effects

- Keep reducers pure and synchronous. Pass time, request IDs, and other external inputs as event
  data, and serialize events per view model so transitions do not interleave.
- Define concrete framework-owned types, such as the effect ID and API request, using the optional
  binding features recommended above. Let the app crate combine these with its own concrete state,
  event, and effect types. Keep all exported types free of generics; convert generic internal
  state into concrete exported records if needed.
- Give every effect an ID. Carry that ID in the start effect, the result or failure event, and the
  cancellation effect. Ignore results for IDs that are no longer active. When a screen closes,
  deactivate its outstanding effects and return cancellation data so the platform can cancel the
  matching work.
- For API calls, have Rust build a concrete request record containing the method, path, ordered
  headers, and optional body bytes. The platform only transports bytes and returns the response
  bytes, together with the effect ID, to Rust, which parses them into an event. Account for the
  different byte representations listed above.
- Define core observers without requiring UniFFI or WASM types in the default build. Have the app
  crate adapt them to a UniFFI callback interface and a JavaScript function. Notify observers after
  releasing state and observer locks, and queue or otherwise serialize events dispatched by an
  observer so that AID-72's ordering guarantee holds.
- Do not require threads, thread spawning, or platform-specific async runtimes in the core; it must
  compile natively and for WASM. The \`Send + Sync\` requirement observed on the native UniFFI
  callback should stay at the native app boundary.
- Use the same tagged enum representation for versioned golden JSON fixtures and WASM data.

### AID-73: router and navigation state

- Navigation is state. Keep the router's current stacks, modals, and tabs as serializable owned
  values. Platforms render this state and do not apply push, pop, present, dismiss, or similar
  imperative navigation commands.
- Accept navigation inputs as concrete events into the router, including requests to open a route,
  go back (swipe-back and browser back), dismiss a modal, replace a route, reset to a route, and
  switch tabs. The router updates its navigation state, and the platform re-renders from the new
  snapshot.
- Return typed errors for invalid navigation, and keep the root screen when a back event occurs
  at the root.
- Define routes with serializable paths and parameters. The router may be generic over the app's
  route type internally. Export a concrete navigation record specialized for that route, embedding
  any concrete framework-owned navigation types through the same optional binding features as
  AID-72.

### AID-74: coordinators, guards, and deep links

- Represent coordinator identity, start and finish results, and child lifecycles with concrete
  data. Coordinators and child-to-parent forwarding stay inside Rust; do not export coordinator
  trait objects or router-generic interfaces.
- When a child does not handle a route, forward it to the parent within Rust. If a coordinator
  lifecycle result must be visible to platforms, return a concrete enum or expose it through the
  navigation snapshot.
- Model guard decisions as a concrete enum such as allow, deny, or redirect, carrying a typed error
  or a destination route. Keep guard implementations inside Rust or restrict external guards to
  UniFFI callback interfaces and JavaScript functions, with concrete input and output data.
- Parse deep links from a string into the app's concrete route enum. Return typed errors that
  distinguish unknown links from malformed links. Platforms send the parsed route or the deep link
  as an event.
- Coordinators update the router's navigation state in response to events. Platforms render that
  state and do not receive one-off navigation commands.
- If this ticket introduces shared concrete coordinator types that cross the boundary, use the
  same optional binding features. Otherwise, keep the internal coordinator logic generic and let
  the app crate export concrete types.

## Platform Libraries

These notes apply to the thin adapters in \`aid-ios\`, \`aid-android\`, \`aid-desktop\`, and the web
layer.

- **Swift**: handle PascalCase error cases. \`StateObserver\` requires \`AnyObject, Sendable\`;
  deliver updates on \`@MainActor\` for SwiftUI. Compile generated app and framework Swift files
  together in the same module.
- **Kotlin**: expect \`*Exception\` names for UniFFI errors, treat generated records with mutable
  \`var\` fields as immutable snapshots, close or dispose app handles, and include each generated
  framework package.
- **Web / TypeScript**: wrap the untyped \`Function\` observer registration and thrown error objects
  in a small typed facade.
- **All platforms**: render navigation state from snapshots, report user navigation back as events,
  execute effects, and return results tagged with the original effect ID.
- **CI**: \`scripts/verify.sh\` validates formatting, native Clippy, native tests including UniFFI
  generation, and a WASM \`cargo check\`. This spike required no changes to
  \`.github/workflows/rust-ci.yml\`. If the framework adds optional binding features, make sure
  verification builds those features on both targets; a dependent app crate that enables them is
  sufficient to compile them through the workspace build.
