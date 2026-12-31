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
# Native runner (builds the replay_items_fixtures binary; never rewrites fixtures).
cargo run --manifest-path "$CRATE_DIR/Cargo.toml" --bin replay_items_fixtures --locked -- "$CRATE_DIR/fixtures/items"
# WASM runner against the same fixtures.
node "$SCRIPT_DIR/replay_items_wasm.cjs" --bindings-dir "$WASM_DIR" "$CRATE_DIR/fixtures/items"
echo "ok: items conformance matches for native Rust and WASM bindings"
