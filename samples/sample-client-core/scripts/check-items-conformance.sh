#!/usr/bin/env bash
set -euo pipefail
if [[ $# -ne 2 ]]; then
  echo "usage: check-items-conformance.sh <generated-bindings-dir> <wasm-bindings-dir>" >&2
  exit 2
fi
GENERATED_DIR="$1"
WASM_DIR="$2"
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
CRATE_DIR="$(cd "$SCRIPT_DIR/.." && pwd)"
REPO_ROOT="$(cd "$CRATE_DIR/../.." && pwd)"
TRANSITION_FIXTURE="$REPO_ROOT/crates/aid-mvvm-router/fixtures/transitions/navigation_transitions.json"
# Native runner (builds the replay_items_fixtures binary; never rewrites fixtures).
cargo run --manifest-path "$CRATE_DIR/Cargo.toml" --bin replay_items_fixtures --locked -- "$CRATE_DIR/fixtures/items"
# WASM runner against the same fixtures.
node "$SCRIPT_DIR/replay_items_wasm.cjs" --bindings-dir "$WASM_DIR" "$CRATE_DIR/fixtures/items"
# Demo tour fixture with both runners.
cargo run --manifest-path "$CRATE_DIR/Cargo.toml" --bin replay_items_fixtures --locked -- "$CRATE_DIR/fixtures/demo"
node "$SCRIPT_DIR/replay_items_wasm.cjs" --bindings-dir "$WASM_DIR" "$CRATE_DIR/fixtures/demo"

# Transition conformance: native Rust test, Python UniFFI bindings, and WASM bindings.
cargo test -p aid-mvvm-router --test transition_conformance --locked
python3 "$SCRIPT_DIR/replay_transition_python.py" --bindings-dir "$GENERATED_DIR" "$TRANSITION_FIXTURE"
node "$SCRIPT_DIR/replay_transition_wasm.cjs" --bindings-dir "$WASM_DIR" "$TRANSITION_FIXTURE"

# Prove both runners compare recorded errors: remove the expected error
# from the first rejected step of a temporary copy only, and require both
# runners to fail on that step, naming the error field.
TMP_DIR="$(mktemp -d)"
trap 'rm -rf "$TMP_DIR"' EXIT
MUTATED_STEP="$(python3 - "$CRATE_DIR/fixtures/items" "$TMP_DIR/mutated.json" <<'PY'
import json, pathlib, sys
fixture_dir, output = pathlib.Path(sys.argv[1]), pathlib.Path(sys.argv[2])
for path in sorted(fixture_dir.glob("*.json")):
    document = json.loads(path.read_text())
    if document.get("name") != "rejected_event_errors_sequence" and "rejected_event_errors_sequence" not in path.name:
        continue
    for index, step in enumerate(document["steps"]):
        if step.get("expected", {}).get("error") is not None:
            del step["expected"]["error"]
            output.write_text(json.dumps(document))
            print(index)
            raise SystemExit(0)
raise SystemExit("no recorded error found in rejected_event_errors_sequence fixture")
PY
)"
if node "$SCRIPT_DIR/replay_items_wasm.cjs" --bindings-dir "$WASM_DIR" "$TMP_DIR/mutated.json" >"$TMP_DIR/wasm.log" 2>&1; then
  echo "error: WASM runner accepted a fixture with a removed recorded error" >&2
  exit 1
fi
grep -q "step $MUTATED_STEP" "$TMP_DIR/wasm.log" || { echo "error: WASM runner did not report step $MUTATED_STEP: $(cat "$TMP_DIR/wasm.log")" >&2; exit 1; }
grep -qF 'differs in fields ["error"]' "$TMP_DIR/wasm.log" || { echo "error: WASM runner did not report exactly the error field differing: $(cat "$TMP_DIR/wasm.log")" >&2; exit 1; }
if cargo run --manifest-path "$CRATE_DIR/Cargo.toml" --bin replay_items_fixtures --locked -- "$TMP_DIR/mutated.json" >"$TMP_DIR/native.log" 2>&1; then
  echo "error: native runner accepted a fixture with a removed recorded error" >&2
  exit 1
fi
grep -q "step $MUTATED_STEP" "$TMP_DIR/native.log" || { echo "error: native runner did not report step $MUTATED_STEP: $(cat "$TMP_DIR/native.log")" >&2; exit 1; }
grep -qF 'differs in fields ["error"]' "$TMP_DIR/native.log" || { echo "error: native runner did not report exactly the error field differing: $(cat "$TMP_DIR/native.log")" >&2; exit 1; }
echo "ok: both runners rejected the fixture with a changed error"
echo "ok: items conformance matches for native Rust and WASM bindings"
echo "ok: transition conformance matches for native Rust, Python UniFFI, and WASM bindings"
