#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."
TARGET="nodejs"
while [ $# -gt 0 ]; do
  case "$1" in
    --target) TARGET="$2"; shift 2 ;;
    *) echo "error: unknown argument: $1" >&2; exit 2 ;;
  esac
done
command -v wasm-bindgen >/dev/null 2>&1 || { echo "error: wasm-bindgen CLI is required" >&2; exit 1; }
cargo build --lib --release --locked --target wasm32-unknown-unknown
mkdir -p generated/wasm
wasm-bindgen --target "$TARGET" --typescript --out-dir generated/wasm target/wasm32-unknown-unknown/release/*.wasm
