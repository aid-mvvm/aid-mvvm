#!/usr/bin/env bash
# Package WASM/TypeScript bindings for samples/sample-client-core as an npm tarball.
#
# Usage:
#   pack-wasm-npm.sh [--out-dir DIR] [--target nodejs|bundler|web] [--bindings-dir DIR]
#
# Defaults:
#   --out-dir  samples/sample-client-core/generated/npm
#   --target   nodejs
#   --bindings-dir  unset; when unset, build the bindings.
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
CRATE_DIR="$(cd "$SCRIPT_DIR/.." && pwd)"
OUT_DIR="$CRATE_DIR/generated/npm"
TARGET="nodejs"
BINDINGS_DIR=""

usage() {
  echo "Usage: $0 [--out-dir DIR] [--target nodejs|bundler|web] [--bindings-dir DIR]" >&2
}

while [ $# -gt 0 ]; do
  case "$1" in
    --out-dir)
      if [ $# -lt 2 ]; then
        echo "error: --out-dir requires a value" >&2
        usage
        exit 2
      fi
      OUT_DIR="$2"
      shift 2
      ;;
    --out-dir=*)
      OUT_DIR="${1#--out-dir=}"
      if [ -z "$OUT_DIR" ]; then
        echo "error: --out-dir requires a value" >&2
        usage
        exit 2
      fi
      shift
      ;;
    --target)
      if [ $# -lt 2 ]; then
        echo "error: --target requires a value" >&2
        usage
        exit 2
      fi
      TARGET="$2"
      shift 2
      ;;
    --target=*)
      TARGET="${1#--target=}"
      shift
      ;;
    --bindings-dir)
      if [ $# -lt 2 ]; then
        echo "error: --bindings-dir requires a value" >&2
        usage
        exit 2
      fi
      BINDINGS_DIR="$2"
      shift 2
      ;;
    --bindings-dir=*)
      BINDINGS_DIR="${1#--bindings-dir=}"
      if [ -z "$BINDINGS_DIR" ]; then
        echo "error: --bindings-dir requires a value" >&2
        usage
        exit 2
      fi
      shift
      ;;
    -h|--help)
      usage
      exit 0
      ;;
    *)
      echo "error: unknown argument: $1" >&2
      usage
      exit 2
      ;;
  esac
done

case "$TARGET" in
  nodejs|bundler|web) ;;
  *)
    echo "error: --target must be one of: nodejs, bundler, web" >&2
    usage
    exit 2
    ;;
esac

if [ -z "$OUT_DIR" ]; then
  echo "error: --out-dir must not be empty" >&2
  exit 2
fi

# Resolve the output directory to an absolute path.
case "$OUT_DIR" in
  /*) ;;
  *) OUT_DIR="$(pwd)/$OUT_DIR" ;;
esac

if [ -n "$BINDINGS_DIR" ]; then
  case "$BINDINGS_DIR" in
    /*) ;;
    *) BINDINGS_DIR="$(pwd)/$BINDINGS_DIR" ;;
  esac
fi

# Read the crate version from the [package] table of the sample crate.
CARGO_TOML="$CRATE_DIR/Cargo.toml"
if [ ! -f "$CARGO_TOML" ]; then
  echo "error: Cargo.toml not found at $CARGO_TOML" >&2
  exit 1
fi

VERSION="$(awk '
  /^\[package\]/ { in_package=1; next }
  /^\[/ { in_package=0 }
  in_package && /^version[[:space:]]*=/ { gsub(/"/, "", $3); print $3; exit }
' "$CARGO_TOML")"
if [ -z "$VERSION" ]; then
  echo "error: could not determine version from $CARGO_TOML" >&2
  exit 1
fi

TMP_WORK=""
cleanup() {
  if [ -n "${TMP_WORK:-}" ] && [ -d "$TMP_WORK" ]; then
    rm -rf "$TMP_WORK"
  fi
}
trap cleanup EXIT

TMP_PARENT="${TMPDIR:-$HOME/.cache}"
mkdir -p "$TMP_PARENT"
TMP_WORK="$(mktemp -d "$TMP_PARENT/pack-wasm-npm.XXXXXX")"

if [ -z "$BINDINGS_DIR" ]; then
  BINDINGS_DIR="$TMP_WORK/bindings"
  echo "Building bindings for target $TARGET..." >&2
  "$SCRIPT_DIR/build-wasm-bindings.sh" --out-dir "$BINDINGS_DIR" --target "$TARGET" >&2
fi

for expected in sample_client_core.js sample_client_core.d.ts sample_client_core_bg.wasm sample_client_core_bg.wasm.d.ts; do
  if [ ! -f "$BINDINGS_DIR/$expected" ]; then
    echo "error: expected binding output not found: $BINDINGS_DIR/$expected" >&2
    exit 1
  fi
done

if [ ! -d "$BINDINGS_DIR/snippets" ] || [ -z "$(find "$BINDINGS_DIR/snippets" -type f -name "*.js" -print -quit 2>/dev/null)" ]; then
  echo "error: expected at least one JavaScript snippet under $BINDINGS_DIR/snippets" >&2
  exit 1
fi

STAGING_DIR="$TMP_WORK/package-src"
mkdir -p "$STAGING_DIR"

cp -- "$BINDINGS_DIR/sample_client_core.js" "$STAGING_DIR/sample_client_core.js"
cp -- "$BINDINGS_DIR/sample_client_core.d.ts" "$STAGING_DIR/sample_client_core.d.ts"
cp -- "$BINDINGS_DIR/sample_client_core_bg.wasm" "$STAGING_DIR/sample_client_core_bg.wasm"
cp -- "$BINDINGS_DIR/sample_client_core_bg.wasm.d.ts" "$STAGING_DIR/sample_client_core_bg.wasm.d.ts"
cp -R -- "$BINDINGS_DIR/snippets" "$STAGING_DIR/snippets"

printf '%s\n' \
  '{' \
  '  "name": "sample-client-core",' \
  "  \"version\": \"$VERSION\"," \
  "  \"description\": \"Sample client-core WASM/TypeScript bindings (wasm-bindgen target: $TARGET).\"," \
  '  "license": "MIT",' \
  '  "main": "sample_client_core.js",' \
  '  "types": "sample_client_core.d.ts",' \
  '  "files": [' \
  '    "sample_client_core.js",' \
  '    "sample_client_core.d.ts",' \
  '    "sample_client_core_bg.wasm",' \
  '    "sample_client_core_bg.wasm.d.ts",' \
  '    "snippets"' \
  '  ]' \
  '}' > "$STAGING_DIR/package.json"

mkdir -p "$TMP_WORK/npm-cache" "$TMP_WORK/pack"

echo "Packing npm tarball..." >&2
(cd "$STAGING_DIR" && npm_config_cache="$TMP_WORK/npm-cache" npm pack --pack-destination "$TMP_WORK/pack") >&2

PACKED_TARBALL="$TMP_WORK/pack/sample-client-core-$VERSION.tgz"
if [ ! -f "$PACKED_TARBALL" ]; then
  echo "error: expected npm pack output not found: $PACKED_TARBALL" >&2
  exit 1
fi

mkdir -p "$OUT_DIR"
FINAL_TARBALL="$OUT_DIR/sample-client-core-v$VERSION-wasm.tgz"
mv -- "$PACKED_TARBALL" "$FINAL_TARBALL"

TARBALL_CONTENTS="$(tar -tzf "$FINAL_TARBALL")"
for expected in \
  package/package.json \
  package/sample_client_core.js \
  package/sample_client_core.d.ts \
  package/sample_client_core_bg.wasm \
  package/sample_client_core_bg.wasm.d.ts; do
  if ! printf '%s\n' "$TARBALL_CONTENTS" | grep -qxF "$expected"; then
    echo "error: tarball $FINAL_TARBALL does not contain $expected" >&2
    exit 1
  fi
done

if ! printf '%s\n' "$TARBALL_CONTENTS" | grep -q '^package/snippets/'; then
  echo "error: tarball $FINAL_TARBALL does not contain any file under package/snippets/" >&2
  exit 1
fi

VERIFY_DIR="$TMP_WORK/verify"
mkdir -p "$VERIFY_DIR"
tar -xzf "$FINAL_TARBALL" -C "$VERIFY_DIR" package/package.json

PACKED_VERSION="$(awk -F'"' '/"version"/ { print $4; exit }' "$VERIFY_DIR/package/package.json")"
if [ "$PACKED_VERSION" != "$VERSION" ]; then
  echo "error: tarball package.json version $PACKED_VERSION does not match crate version $VERSION" >&2
  exit 1
fi

echo "$FINAL_TARBALL"
