#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
SAMPLE_DIR="$(cd "$SCRIPT_DIR/.." && pwd)"
REPO_DIR="$(cd "$SAMPLE_DIR/../.." && pwd)"

OUT_DIR=""
while [ $# -gt 0 ]; do
  case "$1" in
    --out-dir)
      if [ $# -lt 2 ]; then
        echo "--out-dir requires a path argument" >&2
        exit 1
      fi
      OUT_DIR="$2"
      shift 2
      ;;
    *)
      echo "unknown argument: $1" >&2
      exit 1
      ;;
  esac
done

CREATED_OUT_DIR=0
if [ -z "$OUT_DIR" ]; then
  OUT_DIR="$(mktemp -d)"
  CREATED_OUT_DIR=1
fi

cleanup() {
  if [ "$CREATED_OUT_DIR" -eq 1 ] && [ -n "$OUT_DIR" ]; then
    rm -rf "$OUT_DIR"
  fi
}
trap cleanup EXIT

# Resolve OUT_DIR to an absolute path.
case "$OUT_DIR" in
  /*) ;;
  *) OUT_DIR="$PWD/$OUT_DIR" ;;
esac

if [ -z "${JNA_JAR:-}" ]; then
  echo "JNA_JAR environment variable is not set; it must point to an existing JNA jar" >&2
  exit 1
fi
if [ ! -f "$JNA_JAR" ]; then
  echo "JNA_JAR does not point to an existing file: $JNA_JAR" >&2
  exit 1
fi

if [ -n "${KOTLINC:-}" ]; then
  KOTLINC_BIN="$KOTLINC"
  if [ ! -x "$KOTLINC_BIN" ]; then
    echo "KOTLINC does not point to an executable: $KOTLINC_BIN" >&2
    exit 1
  fi
else
  KOTLINC_BIN="$(command -v kotlinc || true)"
  if [ -z "$KOTLINC_BIN" ]; then
    echo "kotlinc not found in PATH and KOTLINC is not set" >&2
    exit 1
  fi
fi

BINDINGS_DIR="$OUT_DIR/bindings"

"$REPO_DIR/samples/sample-client-core/scripts/generate-bindings.sh" --out-dir "$BINDINGS_DIR"

for expected in \
  "kotlin/uniffi/aid_mvvm_core/aid_mvvm_core.kt" \
  "kotlin/uniffi/aid_mvvm_router/aid_mvvm_router.kt" \
  "kotlin/uniffi/sample_client_core/sample_client_core.kt"
do
  if [ ! -f "$BINDINGS_DIR/$expected" ]; then
    echo "expected generated Kotlin file not found: $BINDINGS_DIR/$expected" >&2
    exit 1
  fi
done

mapfile -t KT_FILES < <(find "$BINDINGS_DIR/kotlin" -type f -name '*.kt' | sort)
if [ "${#KT_FILES[@]}" -eq 0 ]; then
  echo "no generated .kt files found under $BINDINGS_DIR/kotlin" >&2
  exit 1
fi

"$KOTLINC_BIN" -cp "$JNA_JAR" -d "$OUT_DIR/classes" "${KT_FILES[@]}"

echo "Kotlin bindings generated and compiled successfully to $OUT_DIR/classes"

# Transition conformance: build the sample client-core native library
# (the cdylib that includes UniFFI scaffolding), compile the replay
# script against the generated bindings, and run it.
if ! command -v cargo >/dev/null 2>&1; then
  echo "error: cargo is required to build the native library for the Kotlin transition replay" >&2
  exit 1
fi
cargo build --manifest-path "$SAMPLE_DIR/Cargo.toml" --lib --locked

TARGET_DIR="${CARGO_TARGET_DIR:-$REPO_DIR/target}"
LIB=""
LIB_DIR=""
for search_dir in "$TARGET_DIR/debug" "$SAMPLE_DIR/target/debug" "$REPO_DIR/target/debug"; do
  for ext in so dylib dll; do
    candidate="$search_dir/libsample_client_core.$ext"
    if [ -f "$candidate" ]; then
      LIB="$candidate"
      LIB_DIR="$search_dir"
      break 2
    fi
  done
done
if [ -z "$LIB" ]; then
  echo "error: compiled libsample_client_core library not found in $TARGET_DIR/debug, $SAMPLE_DIR/target/debug, or $REPO_DIR/target/debug" >&2
  exit 1
fi

"$KOTLINC_BIN" -cp "$JNA_JAR" -d "$OUT_DIR/transition-classes" "${KT_FILES[@]}" "$SCRIPT_DIR/replay_transition_kotlin.kt"

TRANSITION_FIXTURE="$REPO_DIR/crates/aid-mvvm-router/fixtures/transitions/navigation_transitions.json"
if [ ! -f "$TRANSITION_FIXTURE" ]; then
  echo "error: transition fixture not found: $TRANSITION_FIXTURE" >&2
  exit 1
fi

KOTLIN_STDLIB=""
for candidate in "$(dirname "$KOTLINC_BIN")/../lib/kotlin-stdlib.jar" "$(dirname "$KOTLINC_BIN")/kotlin-stdlib.jar"; do
  if [ -f "$candidate" ]; then
    KOTLIN_STDLIB="$candidate"
    break
  fi
done
if [ -n "$KOTLIN_STDLIB" ] && command -v java >/dev/null 2>&1; then
  LD_LIBRARY_PATH="${LIB_DIR}${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}" java -Djava.library.path="$LIB_DIR" -Djna.library.path="$LIB_DIR" -cp "$OUT_DIR/transition-classes:$JNA_JAR:$KOTLIN_STDLIB" Replay_transition_kotlinKt "$TRANSITION_FIXTURE"
elif command -v kotlin >/dev/null 2>&1; then
  LD_LIBRARY_PATH="${LIB_DIR}${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}" kotlin -J-Djna.library.path="$LIB_DIR" -cp "$OUT_DIR/transition-classes:$JNA_JAR" Replay_transition_kotlinKt "$TRANSITION_FIXTURE"
else
  echo "error: neither kotlin-stdlib.jar nor a kotlin launcher was found to run the Kotlin transition replay" >&2
  exit 1
fi

echo "ok: Kotlin transition conformance replay passed"

# Items conformance: compile the items replay script against the generated
# bindings and run it against the items fixtures.
"$KOTLINC_BIN" -cp "$JNA_JAR" -d "$OUT_DIR/items-classes" "${KT_FILES[@]}" "$SCRIPT_DIR/replay_items_kotlin.kt"

if [ -n "$KOTLIN_STDLIB" ] && command -v java >/dev/null 2>&1; then
  LD_LIBRARY_PATH="${LIB_DIR}${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}" java -Djava.library.path="$LIB_DIR" -Djna.library.path="$LIB_DIR" -cp "$OUT_DIR/items-classes:$JNA_JAR:$KOTLIN_STDLIB" Replay_items_kotlinKt "$SAMPLE_DIR/fixtures/items"
elif command -v kotlin >/dev/null 2>&1; then
  LD_LIBRARY_PATH="${LIB_DIR}${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}" kotlin -J-Djna.library.path="$LIB_DIR" -cp "$OUT_DIR/items-classes:$JNA_JAR" Replay_items_kotlinKt "$SAMPLE_DIR/fixtures/items"
else
  echo "error: neither kotlin-stdlib.jar nor a kotlin launcher was found to run the Kotlin items replay" >&2
  exit 1
fi

echo "ok: Kotlin items conformance replay passed"
