#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
CRATE_DIR="$(cd "$SCRIPT_DIR/.." && pwd)"
REPO_ROOT="$(cd "$CRATE_DIR/../.." && pwd)"

OUT_DIR=""

usage() {
  echo "Usage: $0 [--out-dir <dir>]" >&2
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
      if [ -n "$OUT_DIR" ] && [ "${OUT_DIR#/}" = "$OUT_DIR" ]; then
        OUT_DIR="$PWD/$OUT_DIR"
      fi
      shift 2
      ;;
    --out-dir=*)
      OUT_DIR="${1#--out-dir=}"
      if [ -n "$OUT_DIR" ] && [ "${OUT_DIR#/}" = "$OUT_DIR" ]; then
        OUT_DIR="$PWD/$OUT_DIR"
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

cd "$REPO_ROOT"

if ! command -v swiftc >/dev/null 2>&1; then
  echo "skip: swiftc not found; the Swift conformance check needs macOS with Swift"
  exit 0
fi

if ! command -v python3 >/dev/null 2>&1; then
  echo "error: python3 is required but was not found on PATH" >&2
  exit 1
fi
if ! command -v cargo >/dev/null 2>&1; then
  echo "error: cargo is required but was not found on PATH" >&2
  exit 1
fi

if [ -n "$OUT_DIR" ]; then
  mkdir -p "$OUT_DIR"
  WORK_DIR="$OUT_DIR"
else
  BASE="${TMPDIR:-$CRATE_DIR/generated}"
  mkdir -p "$BASE"
  WORK_DIR="$(mktemp -d "${BASE%/}/check-swift-conformance.XXXXXX")"
  trap 'rm -rf "$WORK_DIR"' EXIT
fi

cargo build --manifest-path "$CRATE_DIR/Cargo.toml" --lib --locked

TARGET_DIR="${CARGO_TARGET_DIR:-$CRATE_DIR/target}"
LIB_DIR="$TARGET_DIR/debug"
LIB=""
for ext in dylib so dll; do
  candidate="$LIB_DIR/libsample_client_core.$ext"
  if [ -f "$candidate" ]; then
    LIB="$candidate"
    break
  fi
done
if [ -z "$LIB" ]; then
  echo "error: compiled libsample_client_core library not found in $LIB_DIR" >&2
  exit 1
fi

"$CRATE_DIR/scripts/generate-bindings.sh" --out-dir "$WORK_DIR/generated"

SWIFT_DIR="$WORK_DIR/generated/swift"
if [ ! -d "$SWIFT_DIR" ]; then
  echo "error: generated Swift bindings not found in $SWIFT_DIR" >&2
  exit 1
fi

MODS_DIR="$WORK_DIR/mods"
mkdir -p "$MODS_DIR"

shopt -s nullglob
swift_files=("$SWIFT_DIR"/*.swift)
header_files=("$SWIFT_DIR"/*.h)
modulemap_files=("$SWIFT_DIR"/*.modulemap)
shopt -u nullglob

if [ "${#swift_files[@]}" -eq 0 ]; then
  echo "error: no generated Swift files found in $SWIFT_DIR" >&2
  exit 1
fi

cp "${swift_files[@]}" "$MODS_DIR/"
if [ "${#header_files[@]}" -gt 0 ]; then
  cp "${header_files[@]}" "$MODS_DIR/"
fi

: > "$MODS_DIR/module.modulemap"
for modulemap in "${modulemap_files[@]}"; do
  cat "$modulemap" >> "$MODS_DIR/module.modulemap"
  printf '\n' >> "$MODS_DIR/module.modulemap"
done

cp "$CRATE_DIR/scripts/replay_swift.swift" "$MODS_DIR/main.swift"

if [ -n "${SWIFT_TARGET:-}" ]; then
  swiftc -target "$SWIFT_TARGET" -I "$MODS_DIR" -L "$LIB_DIR" -lsample_client_core "$MODS_DIR"/*.swift -o "$WORK_DIR/replay_swift"
else
  swiftc -I "$MODS_DIR" -L "$LIB_DIR" -lsample_client_core "$MODS_DIR"/*.swift -o "$WORK_DIR/replay_swift"
fi

cargo build --manifest-path "$CRATE_DIR/Cargo.toml" --bin replay_golden --locked

REPLAY_GOLDEN="$TARGET_DIR/debug/replay_golden"
if [ ! -x "$REPLAY_GOLDEN" ] && [ -x "$TARGET_DIR/debug/replay_golden.exe" ]; then
  REPLAY_GOLDEN="$TARGET_DIR/debug/replay_golden.exe"
fi
if [ ! -x "$REPLAY_GOLDEN" ]; then
  echo "error: compiled replay_golden binary not found in $TARGET_DIR/debug" >&2
  exit 1
fi

shopt -s nullglob
fixtures=("$CRATE_DIR"/fixtures/conformance/*.json)
shopt -u nullglob
if [ "${#fixtures[@]}" -eq 0 ]; then
  echo "error: no conformance fixtures found in $CRATE_DIR/fixtures/conformance" >&2
  exit 1
fi

count=0
for fixture in "${fixtures[@]}"; do
  base="$(basename "$fixture")"
  native_out="$WORK_DIR/$base.native.json"
  swift_out="$WORK_DIR/$base.swift.json"
  "$REPLAY_GOLDEN" "$fixture" --out "$native_out"
  "$WORK_DIR/replay_swift" "$fixture" --out "$swift_out"
  python3 "$CRATE_DIR/scripts/compare_conformance.py" "$fixture" "$native_out" "$swift_out"
  count=$((count + 1))
done

# Transition conformance through Swift (swiftc is present, otherwise we skipped above).
TRANSITION_FIXTURE="$REPO_ROOT/crates/aid-mvvm-router/fixtures/transitions/navigation_transitions.json"
if [ ! -f "$TRANSITION_FIXTURE" ]; then
  echo "error: transition fixture not found: $TRANSITION_FIXTURE" >&2
  exit 1
fi
TRANSITION_MODS_DIR="$WORK_DIR/transition-mods"
mkdir -p "$TRANSITION_MODS_DIR"
cp "${swift_files[@]}" "$TRANSITION_MODS_DIR/"
if [ "${#header_files[@]}" -gt 0 ]; then
  cp "${header_files[@]}" "$TRANSITION_MODS_DIR/"
fi
: > "$TRANSITION_MODS_DIR/module.modulemap"
for modulemap in "${modulemap_files[@]}"; do
  cat "$modulemap" >> "$TRANSITION_MODS_DIR/module.modulemap"
  printf '\n' >> "$TRANSITION_MODS_DIR/module.modulemap"
done
cp "$CRATE_DIR/scripts/replay_transition_swift.swift" "$TRANSITION_MODS_DIR/main.swift"
if [ -n "${SWIFT_TARGET:-}" ]; then
  swiftc -target "$SWIFT_TARGET" -I "$TRANSITION_MODS_DIR" -L "$LIB_DIR" -lsample_client_core "$TRANSITION_MODS_DIR"/*.swift -o "$WORK_DIR/replay_transition_swift"
else
  swiftc -I "$TRANSITION_MODS_DIR" -L "$LIB_DIR" -lsample_client_core "$TRANSITION_MODS_DIR"/*.swift -o "$WORK_DIR/replay_transition_swift"
fi
"$WORK_DIR/replay_transition_swift" "$TRANSITION_FIXTURE"

# Items conformance through Swift (swiftc is present, otherwise we skipped above).
ITEMS_MODS_DIR="$WORK_DIR/items-mods"
mkdir -p "$ITEMS_MODS_DIR"
cp "${swift_files[@]}" "$ITEMS_MODS_DIR/"
if [ "${#header_files[@]}" -gt 0 ]; then
  cp "${header_files[@]}" "$ITEMS_MODS_DIR/"
fi
: > "$ITEMS_MODS_DIR/module.modulemap"
for modulemap in "${modulemap_files[@]}"; do
  cat "$modulemap" >> "$ITEMS_MODS_DIR/module.modulemap"
  printf '\n' >> "$ITEMS_MODS_DIR/module.modulemap"
done
cp "$CRATE_DIR/scripts/replay_items_swift.swift" "$ITEMS_MODS_DIR/main.swift"
if [ -n "${SWIFT_TARGET:-}" ]; then
  swiftc -target "$SWIFT_TARGET" -I "$ITEMS_MODS_DIR" -L "$LIB_DIR" -lsample_client_core "$ITEMS_MODS_DIR"/*.swift -o "$WORK_DIR/replay_items_swift"
else
  swiftc -I "$ITEMS_MODS_DIR" -L "$LIB_DIR" -lsample_client_core "$ITEMS_MODS_DIR"/*.swift -o "$WORK_DIR/replay_items_swift"
fi
"$WORK_DIR/replay_items_swift" "$CRATE_DIR/fixtures/items"

ls -l "$LIB" "$WORK_DIR/replay_swift"

echo "ok: Swift conformance matches native Rust for $count fixture(s)"
echo "ok: Swift transition conformance replay passed"
echo "ok: Swift items conformance replay passed"
