#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
CRATE="$ROOT/samples/sample-client-core"
PACKAGE_DIR="$ROOT/packages/react"

TMP_OUT="$(mktemp -d)"
trap 'rm -rf "$TMP_OUT"' EXIT

if ! command -v node >/dev/null 2>&1; then
  echo "error: node is required to verify @aid-mvvm/react but was not found on PATH" >&2
  exit 1
fi

if ! command -v npm >/dev/null 2>&1; then
  echo "error: npm is required to verify @aid-mvvm/react but was not found on PATH" >&2
  exit 1
fi

bash "$CRATE/scripts/build-wasm-bindings.sh" --out-dir "$TMP_OUT/wasm" --target nodejs

cd "$PACKAGE_DIR"
npm ci --no-audit --no-fund
npm run typecheck

if ! AID_WASM_BINDINGS_DIR="$TMP_OUT/wasm" npm test >"$TMP_OUT/react-test.log" 2>&1; then
  cat "$TMP_OUT/react-test.log"
  exit 1
fi
cat "$TMP_OUT/react-test.log"

if grep -Eq '^# skipped [1-9][0-9]*$|^not ok .*# SKIP|# SKIP|ℹ skipped [1-9][0-9]*|skipped [1-9][0-9]*' "$TMP_OUT/react-test.log"; then
  echo "error: @aid-mvvm/react tests reported skipped tests" >&2
  exit 1
fi

npm run build

if [[ ! -f "$PACKAGE_DIR/dist/hooks.js" ]]; then
  echo "error: expected $PACKAGE_DIR/dist/hooks.js after build" >&2
  exit 1
fi

first_line="$(head -n 1 "$PACKAGE_DIR/dist/hooks.js")"
case "$first_line" in
  '"use client"'*|"'use client'"*)
    ;;
  *)
    echo "error: dist/hooks.js does not start with the \"use client\" directive" >&2
    exit 1
    ;;
esac
