# Conformance fixtures

Shared conformance fixtures use the existing golden JSON format,
`schema_version: 1`. There is no separate fixture format. Core and
router fixtures live under `crates/*/fixtures/golden`; the sample
client core's app-level fixtures live under
`samples/sample-client-core/fixtures/conformance`, and its shared
items fixtures live under `samples/sample-client-core/fixtures/items`.

## Format

```json
{
  "schema_version": 1,
  "name": "list_detail_flow_sequence",
  "description": "optional",
  "config": { "api_base_url": "https://example.test", "environment": "test", "max_items": 10 },
  "initial_state": {},
  "initial_navigation": {},
  "steps": [
    {
      "label": "load list",
      "input": { "kind": "event", "event": { "kind": "load_list" } },
      "expected": {
        "state": {},
        "effects": [],
        "navigation": {},
        "ignored": false,
        "queued": false
      }
    }
  ]
}
```

- `config` is optional. When a fixture has no `config`, the runner
  uses the feature's test config (for items, the same test config as
  the feature's golden tests).
- Inputs: `event`, `effect_result` (`effect_id`, `event`),
  `api_response` (`effect_id`, `response`), or `close_screen`.
- Expected outcomes include `state`, `effects`, `navigation`,
  `ignored`, `cancelled_effects` when non-empty, `queued` when the
  runner records it, and `error` when the call fails
  (`{ "kind": "reducer", "error": ... }`).

## Runners

- Native Rust: `samples/sample-client-core/src/items_conformance.rs`
  (`replay`, `replay_file`, `replay_paths`) and the
  `replay_items_fixtures` binary. It accepts one or more fixture
  file or directory paths (directories: sorted `*.json`), compares
  initial state, initial navigation, and each step's state, effects,
  navigation, ignored flag, cancelled effects, queued flag (when
  present), and error, and stops on the first differing step,
  naming the fixture, step index, label, and differing fields.
- WASM: `samples/sample-client-core/scripts/replay_items_wasm.cjs`
  loads generated Node.js WASM bindings and replays the same
  fixtures through `ItemsApp`, with the same first-difference
  comparison. The older `replay_wasm.cjs` targets `SampleApp`.
- Check script: `samples/sample-client-core/scripts/check-items-conformance.sh
  <generated-bindings-dir> <wasm-bindings-dir>` runs both runners.
  It is wired into `scripts/verify.d/sample-client-core.sh`.

Runners never rewrite fixture files. Normal tests, verification,
and CI never set `AID_MVVM_UPDATE_GOLDENS`. Fixtures change only
through an explicit update command: `scripts/update-goldens.sh
items` (or `core` / `router` / no argument).

## Consuming fixtures in platform repositories

Platform repositories (for example `aid-ios` and `aid-android`)
keep the same JSON files, in the same schema, under their own
fixtures directory (for example `fixtures/items/`). To consume
them:

1. Generate bindings from the app's client-core crate.
2. Construct the app from the fixture's `config` (or the app's
   documented test config when the fixture has none).
3. Assert the constructed initial state and initial navigation
   match the fixture before replaying steps.
4. Replay each step's input through the generated bindings
   (`dispatch`, `submitEffectResult`, `submitApiResponse`, or
   `close`/`closeScreen`), in order.
5. Compare each outcome against `expected` (state, effects,
   navigation, ignored, cancelled effects, queued when present,
   and error). Fail on the first differing step, reporting the
   fixture, step index, label, and differing fields. Do not
   rewrite the fixture to make a test pass; regenerate fixtures
   only through the explicit update command in the client-core
   repository.

Route serialization round trips and navigation guards are checked
against the same fixtures: `serialized_current` must deserialize
back to `current_route` and serialize to the same route, and
router guards (`allow`, `deny`, `redirect`) are evaluated against
routes deserialized from fixture navigation states.
