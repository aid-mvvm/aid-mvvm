#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
CRATE_DIR="$(cd "$SCRIPT_DIR/.." && pwd)"
OUT_DIR="${1:-}"
if [ $# -gt 0 ] && [ "$1" = "--out-dir" ]; then
  OUT_DIR="${2:-$CRATE_DIR/generated}"
elif [ -n "$OUT_DIR" ]; then
  OUT_DIR="$OUT_DIR"
else
  OUT_DIR="$CRATE_DIR/generated"
fi

cargo build --manifest-path "$CRATE_DIR/Cargo.toml" --lib --locked

LIB=""
for ext in so dylib dll; do
  candidate="${CARGO_TARGET_DIR:-$CRATE_DIR/target}/debug/libsample_client_core.$ext"
  if [ -f "$candidate" ]; then
    LIB="$candidate"
    break
  fi
done
if [ -z "$LIB" ]; then
  echo "compiled libsample_client_core library not found" >&2
  exit 1
fi

cargo run --manifest-path "$CRATE_DIR/Cargo.toml" --bin generate-bindings --features bindgen-cli --locked -- --library "$LIB" --out-dir "$OUT_DIR"
