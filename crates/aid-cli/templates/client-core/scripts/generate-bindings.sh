#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."
OUT_DIR="generated"
while [ $# -gt 0 ]; do
  case "$1" in
    --out-dir) OUT_DIR="$2"; shift 2 ;;
    *) echo "error: unknown argument: $1" >&2; exit 2 ;;
  esac
done
cargo build --lib --locked
LIB="$(find target/debug -maxdepth 1 -name '*.so' -o -name '*.dylib' -o -name '*.dll' | head -n 1)"
if [ -z "$LIB" ]; then echo "error: built library not found" >&2; exit 1; fi
cargo run --locked --features bindgen-cli --bin generate-bindings -- --library "$LIB" --out-dir "$OUT_DIR"
