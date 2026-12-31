#!/usr/bin/env bash
# Build WASM/TypeScript bindings for samples/sample-client-core.
#
# Usage:
#   build-wasm-bindings.sh [--out-dir DIR] [--target nodejs|bundler|web]
#
# Defaults:
#   --out-dir  samples/sample-client-core/generated/wasm
#   --target   nodejs
#
# The script builds the crate for wasm32-unknown-unknown (release),
# resolves a wasm-bindgen CLI matching the wasm-bindgen version pinned
# in Cargo.lock (PATH, then a cached prebuilt download, then a
# prebuilt download, then `cargo install`), and generates bindings
# with `wasm-bindgen --typescript`. It fails (never skips silently)
# if the CLI version mismatches or the expected outputs are missing.
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
CRATE_DIR="$(cd "$SCRIPT_DIR/.." && pwd)"
OUT_DIR="$CRATE_DIR/generated/wasm"
TARGET="nodejs"

usage() {
  echo "Usage: $0 [--out-dir DIR] [--target nodejs|bundler|web]" >&2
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

LOCK_FILE="$CRATE_DIR/Cargo.lock"
if [ ! -f "$LOCK_FILE" ]; then
  echo "error: Cargo.lock not found at $LOCK_FILE" >&2
  exit 1
fi

# Determine the wasm-bindgen crate version from Cargo.lock.
WASM_BINDGEN_VERSION="$(awk '
  /^\[\[package\]\]/ { found=0; next }
  /^name = "wasm-bindgen"$/ { found=1; next }
  found && /^version = / { gsub(/"/, "", $3); print $3; exit }
' "$LOCK_FILE")"
if [ -z "$WASM_BINDGEN_VERSION" ]; then
  echo "error: could not determine wasm-bindgen version from $LOCK_FILE" >&2
  exit 1
fi

CACHE_BASE="${XDG_CACHE_HOME:-$HOME/.cache}/wasm-bindgen-cli"
CACHE_DIR="$CACHE_BASE/$WASM_BINDGEN_VERSION"

cli_version() {
  # Print the version reported by a wasm-bindgen binary, or nothing.
  local bin="$1"
  local out=""
  if out="$("$bin" --version 2>/dev/null)" || out="$("$bin" -V 2>/dev/null)"; then
    # Expected form: "wasm-bindgen <version>"
    printf '%s' "$out" | awk '{print $2}'
  fi
}

find_cached_cli() {
  if [ -d "$CACHE_DIR" ]; then
    local candidate
    while IFS= read -r candidate; do
      if [ -f "$candidate" ] && [ -x "$candidate" ] && [ "$(cli_version "$candidate")" = "$WASM_BINDGEN_VERSION" ]; then
        printf '%s\n' "$candidate"
        return 0
      fi
    done < <(find "$CACHE_DIR" -type f -name wasm-bindgen 2>/dev/null)
  fi
  return 0
}

WASM_BINDGEN_BIN=""

# 1. A wasm-bindgen on PATH reporting exactly the pinned version.
if command -v wasm-bindgen >/dev/null 2>&1; then
  path_bin="$(command -v wasm-bindgen)"
  if [ "$(cli_version "$path_bin")" = "$WASM_BINDGEN_VERSION" ]; then
    WASM_BINDGEN_BIN="$path_bin"
  fi
fi

# 2. A cached download under the cache dir.
if [ -z "$WASM_BINDGEN_BIN" ]; then
  cached="$(find_cached_cli)"
  if [ -n "$cached" ] && [ "$(cli_version "$cached")" = "$WASM_BINDGEN_VERSION" ]; then
    WASM_BINDGEN_BIN="$cached"
  fi
fi

# 3. Download the prebuilt release archive.
if [ -z "$WASM_BINDGEN_BIN" ]; then
  host=""
  case "$(uname -s)" in
    Linux)
      case "$(uname -m)" in
        x86_64|amd64) host="x86_64-unknown-linux-musl" ;;
        aarch64|arm64) host="aarch64-unknown-linux-musl" ;;
      esac
      ;;
    Darwin)
      case "$(uname -m)" in
        x86_64|amd64) host="x86_64-apple-darwin" ;;
        arm64|aarch64) host="aarch64-apple-darwin" ;;
      esac
      ;;
  esac
  if [ -n "$host" ] && command -v curl >/dev/null 2>&1; then
    mkdir -p "$CACHE_DIR"
    archive="$CACHE_DIR/wasm-bindgen-$WASM_BINDGEN_VERSION-$host.tar.gz"
    url="https://github.com/wasm-bindgen/wasm-bindgen/releases/download/$WASM_BINDGEN_VERSION/wasm-bindgen-$WASM_BINDGEN_VERSION-$host.tar.gz"
    if curl -fsSL -o "$archive" "$url" && tar -xzf "$archive" -C "$CACHE_DIR"; then
      rm -f "$archive"
      cached="$(find_cached_cli)"
      if [ -n "$cached" ] && [ "$(cli_version "$cached")" = "$WASM_BINDGEN_VERSION" ]; then
        WASM_BINDGEN_BIN="$cached"
      fi
    else
      rm -f "$archive"
    fi
  fi
fi

# 4. Fall back to `cargo install`.
if [ -z "$WASM_BINDGEN_BIN" ]; then
  install_root="$CACHE_DIR/install"
  if cargo install wasm-bindgen-cli --version "$WASM_BINDGEN_VERSION" --locked --root "$install_root"; then
    candidate="$install_root/bin/wasm-bindgen"
    if [ -x "$candidate" ] && [ "$(cli_version "$candidate")" = "$WASM_BINDGEN_VERSION" ]; then
      WASM_BINDGEN_BIN="$candidate"
    fi
  fi
fi

# 5. Give up loudly.
if [ -z "$WASM_BINDGEN_BIN" ]; then
  echo "error: could not obtain a wasm-bindgen CLI matching version $WASM_BINDGEN_VERSION" >&2
  echo "error: checked PATH, $CACHE_DIR, prebuilt download, and cargo install" >&2
  exit 1
fi

# Build the crate for wasm32-unknown-unknown.
cargo build --manifest-path "$CRATE_DIR/Cargo.toml" --lib --locked \
  --target wasm32-unknown-unknown --release

WASM_FILE="${CARGO_TARGET_DIR:-$CRATE_DIR/target}/wasm32-unknown-unknown/release/sample_client_core.wasm"
if [ ! -f "$WASM_FILE" ]; then
  echo "error: expected wasm file not found: $WASM_FILE" >&2
  exit 1
fi

mkdir -p "$OUT_DIR"

"$WASM_BINDGEN_BIN" --target "$TARGET" --typescript --out-dir "$OUT_DIR" "$WASM_FILE"

if [ ! -d "$OUT_DIR/snippets" ] || [ -z "$(find "$OUT_DIR/snippets" -type f -name "*.js" -print | head -n 1)" ]; then
  echo "error: expected at least one JavaScript snippet under $OUT_DIR/snippets" >&2
  exit 1
fi

for expected in sample_client_core.js sample_client_core.d.ts sample_client_core_bg.wasm; do
  if [ ! -f "$OUT_DIR/$expected" ]; then
    echo "error: expected binding output not found: $OUT_DIR/$expected" >&2
    exit 1
  fi
done

if ! grep -q 'export class SampleApp' "$OUT_DIR/sample_client_core.d.ts"; then
  echo "error: $OUT_DIR/sample_client_core.d.ts does not declare 'export class SampleApp'" >&2
  exit 1
fi

echo "$OUT_DIR"
