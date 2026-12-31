#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
CRATE="$ROOT/samples/sample-client-core"
REACT_DIR="$ROOT/packages/react"
PACKAGE_DIR="$ROOT/packages/next"

TMP_OUT="$(mktemp -d)"
trap 'rm -rf "$TMP_OUT"' EXIT

if ! command -v node >/dev/null 2>&1; then
  echo "error: node is required to verify @aid-mvvm/next but was not found on PATH" >&2
  exit 1
fi

if ! command -v npm >/dev/null 2>&1; then
  echo "error: npm is required to verify @aid-mvvm/next but was not found on PATH" >&2
  exit 1
fi

bash "$CRATE/scripts/build-wasm-bindings.sh" --out-dir "$TMP_OUT/wasm" --target nodejs

cd "$REACT_DIR"
npm ci --no-audit --no-fund
npm run build

cd "$PACKAGE_DIR"
npm ci --no-audit --no-fund
npm run typecheck

if ! AID_WASM_BINDINGS_DIR="$TMP_OUT/wasm" npm test >"$TMP_OUT/next-test.log" 2>&1; then
  cat "$TMP_OUT/next-test.log"
  exit 1
fi
cat "$TMP_OUT/next-test.log"

if grep -Eq '^# skipped [1-9][0-9]*$|^not ok .*# SKIP|# SKIP|ℹ skipped [1-9][0-9]*|skipped [1-9][0-9]*' "$TMP_OUT/next-test.log"; then
  echo "error: @aid-mvvm/next tests reported skipped tests" >&2
  exit 1
fi

npm run build

for dist_file in dist/sync.js dist/index.js; do
  if [[ ! -f "$PACKAGE_DIR/$dist_file" ]]; then
    echo "error: expected $PACKAGE_DIR/$dist_file after build" >&2
    exit 1
  fi

  first_line="$(head -n 1 "$PACKAGE_DIR/$dist_file")"
  case "$first_line" in
    '"use client"'*|"'use client'"*)
      ;;
    *)
      echo "error: $dist_file does not start with the \"use client\" directive" >&2
      exit 1
      ;;
  esac
done
