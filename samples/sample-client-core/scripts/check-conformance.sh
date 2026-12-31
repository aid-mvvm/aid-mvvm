#!/usr/bin/env bash
set -euo pipefail

if [[ $# -ne 2 ]]; then
  echo "usage: check-conformance.sh <generated-bindings-dir> <wasm-bindings-dir>" >&2
  exit 2
fi

GENERATED_DIR="$1"
WASM_DIR="$2"

if ! command -v python3 >/dev/null 2>&1; then
  echo "error: python3 is required but was not found on PATH" >&2
  exit 1
fi
if ! command -v node >/dev/null 2>&1; then
  echo "error: node is required but was not found on PATH" >&2
  exit 1
fi

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
CRATE_DIR="$(cd "$SCRIPT_DIR/.." && pwd)"

if [[ -n "${TMPDIR:-}" ]]; then
  WORK_DIR="$(mktemp -d "${TMPDIR%/}/check-conformance.XXXXXX")"
else
  WORK_DIR="$(mktemp -d "$GENERATED_DIR/check-conformance.XXXXXX")"
fi
trap 'rm -rf "$WORK_DIR"' EXIT

TARGET_DIR="${CARGO_TARGET_DIR:-$CRATE_DIR/target}"
LIB=""
for candidate in "$TARGET_DIR/debug/libsample_client_core.so" "$TARGET_DIR/debug/libsample_client_core.dylib" "$TARGET_DIR/debug/sample_client_core.dll"; do
  if [[ -f "$candidate" ]]; then
    LIB="$candidate"
    break
  fi
done
if [[ -z "$LIB" ]]; then
  echo "error: compiled libsample_client_core library not found in $TARGET_DIR/debug" >&2
  exit 1
fi
cp "$LIB" "$GENERATED_DIR/python/"

cargo build --manifest-path "$CRATE_DIR/Cargo.toml" --bin replay_golden --locked

shopt -s nullglob
fixtures=("$CRATE_DIR"/fixtures/conformance/*.json)
if [[ ${#fixtures[@]} -eq 0 ]]; then
  echo "error: no conformance fixtures found in $CRATE_DIR/fixtures/conformance" >&2
  exit 1
fi

for fixture in "${fixtures[@]}"; do
  base="$(basename "$fixture")"
  native_out="$WORK_DIR/$base.native.json"
  python_out="$WORK_DIR/$base.python.json"
  wasm_out="$WORK_DIR/$base.wasm.json"
  cargo run --manifest-path "$CRATE_DIR/Cargo.toml" --bin replay_golden --locked -- "$fixture" --out "$native_out"
  python3 "$SCRIPT_DIR/replay_python.py" --bindings-dir "$GENERATED_DIR" "$fixture" --out "$python_out"
  node "$SCRIPT_DIR/replay_wasm.cjs" --bindings-dir "$WASM_DIR" "$fixture" --out "$wasm_out"
  python3 "$SCRIPT_DIR/compare_conformance.py" "$fixture" "$native_out" "$python_out" "$wasm_out"
done

python3 -m unittest discover -s "$CRATE_DIR/tests/conformance" -p '*_test.py'

echo "ok: conformance matches for native Rust, Python UniFFI, and WASM bindings"
