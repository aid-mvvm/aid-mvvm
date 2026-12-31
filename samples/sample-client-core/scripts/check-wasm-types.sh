#!/usr/bin/env bash
set -euo pipefail

if [[ $# -gt 1 ]]; then
  echo "error: usage: check-wasm-types.sh [BINDINGS_DIR]" >&2
  exit 1
fi

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
CRATE="$(cd "$SCRIPT_DIR/.." && pwd)"
TEST_DIR="$CRATE/tests/wasm-types"
BINDINGS_DIR="${1:-$CRATE/generated/wasm}"

if [[ "$BINDINGS_DIR" != /* ]]; then
  BINDINGS_DIR="$PWD/$BINDINGS_DIR"
fi
BINDINGS_DIR_ORIGINAL="$BINDINGS_DIR"
if ! BINDINGS_DIR="$(cd "$BINDINGS_DIR" 2>/dev/null && pwd)"; then
  echo "error: bindings directory not found: $BINDINGS_DIR_ORIGINAL" >&2
  exit 1
fi

if ! command -v npm >/dev/null 2>&1; then
  echo "error: npm is required to check WASM types but was not found on PATH" >&2
  exit 1
fi
if ! command -v node >/dev/null 2>&1; then
  echo "error: node is required to check WASM types but was not found on PATH" >&2
  exit 1
fi

WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT

if [[ ! -f "$TEST_DIR/package-lock.json" ]]; then
  echo "error: package-lock.json not found at $TEST_DIR/package-lock.json" >&2
  exit 1
fi

cp "$TEST_DIR/package.json" "$WORK/package.json"
cp "$TEST_DIR/package-lock.json" "$WORK/package-lock.json"
npm ci --prefix "$WORK" --ignore-scripts --no-audit --no-fund --loglevel=error

PINNED_VERSION="$(node -e 'console.log(require(process.argv[1]).devDependencies.typescript)' "$WORK/package.json")"
ACTUAL_VERSION="$(node "$WORK/node_modules/typescript/bin/tsc" --version)"
if [[ "$ACTUAL_VERSION" != "Version $PINNED_VERSION" ]]; then
  echo "error: expected TypeScript Version $PINNED_VERSION but got $ACTUAL_VERSION" >&2
  exit 1
fi

mkdir -p "$WORK/check"
cp "$TEST_DIR/consumer.ts" "$WORK/check/consumer.ts"
cp "$TEST_DIR/tsconfig.json" "$WORK/check/tsconfig.json"

if [[ ! -f "$BINDINGS_DIR/sample_client_core.d.ts" ]]; then
  echo "error: missing sample_client_core.d.ts in bindings directory: $BINDINGS_DIR" >&2
  exit 1
fi
if [[ ! -f "$BINDINGS_DIR/sample_client_core_bg.wasm.d.ts" ]]; then
  echo "error: missing sample_client_core_bg.wasm.d.ts in bindings directory: $BINDINGS_DIR" >&2
  exit 1
fi

shopt -s nullglob
dts_files=("$BINDINGS_DIR"/*.d.ts)
if [[ ${#dts_files[@]} -eq 0 ]]; then
  echo "error: no .d.ts files found in bindings directory: $BINDINGS_DIR" >&2
  exit 1
fi
cp "${dts_files[@]}" "$WORK/check/"

set +e
node "$WORK/node_modules/typescript/bin/tsc" --project "$WORK/check/tsconfig.json" --noEmit --pretty false
status=$?
set -e
exit "$status"
