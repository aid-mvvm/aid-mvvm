#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
CRATE="$ROOT/samples/sample-client-core"
TMP_OUT="$(mktemp -d)"
trap 'rm -rf "$TMP_OUT"' EXIT

cargo fmt --manifest-path "$CRATE/Cargo.toml" --check
cargo clippy --manifest-path "$CRATE/Cargo.toml" --all-targets --all-features --locked -- -D warnings
cargo build --manifest-path "$CRATE/Cargo.toml" --lib --locked
cargo test --manifest-path "$CRATE/Cargo.toml" --locked
"$CRATE/scripts/generate-bindings.sh" --out-dir "$TMP_OUT"
cargo clippy --manifest-path "$CRATE/Cargo.toml" --locked --target wasm32-unknown-unknown -- -D warnings
bash "$CRATE/scripts/build-wasm-bindings.sh" --out-dir "$TMP_OUT/wasm" --target nodejs
bash "$CRATE/scripts/check-conformance.sh" "$TMP_OUT" "$TMP_OUT/wasm"
bash "$CRATE/scripts/check-items-conformance.sh" "$TMP_OUT" "$TMP_OUT/wasm"
if ! command -v node >/dev/null 2>&1; then
  echo "error: node is required to verify WASM bindings but was not found on PATH" >&2
  exit 1
fi
shopt -s nullglob
wasm_tests=("$CRATE"/tests/wasm/*.test.cjs)
if [[ ${#wasm_tests[@]} -eq 0 ]]; then
  echo "error: no WASM test files found in $CRATE/tests/wasm" >&2
  exit 1
fi
WASM_BINDINGS_DIR="$TMP_OUT/wasm" node --test "${wasm_tests[@]}"
if [ ! -f "$CRATE/tests/wasm-npm/install_tarball.test.cjs" ]; then
  echo "error: npm tarball install test not found at $CRATE/tests/wasm-npm/install_tarball.test.cjs" >&2
  exit 1
fi
npm_pack_output="$(bash "$CRATE/scripts/pack-wasm-npm.sh" --out-dir "$TMP_OUT/npm" --bindings-dir "$TMP_OUT/wasm")"
WASM_NPM_TARBALL="$(printf '%s\n' "$npm_pack_output" | tail -n 1)"
if [ -z "$WASM_NPM_TARBALL" ]; then
  echo "error: pack-wasm-npm.sh did not print a tarball path" >&2
  exit 1
fi
WASM_NPM_TARBALL="$WASM_NPM_TARBALL" node --test "$CRATE/tests/wasm-npm/install_tarball.test.cjs"
bash "$CRATE/scripts/check-wasm-types.sh" "$TMP_OUT/wasm"
PYTHONDONTWRITEBYTECODE=1 python3 "$CRATE/tests/demo_media_manifest_test.py"
