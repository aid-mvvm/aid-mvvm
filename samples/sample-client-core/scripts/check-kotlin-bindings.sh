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
