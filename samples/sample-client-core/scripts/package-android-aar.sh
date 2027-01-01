#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
CRATE_DIR="$(cd "$SCRIPT_DIR/.." && pwd)"
OUT_DIR="$CRATE_DIR/generated/aar"

usage() {
  echo "Usage: $0 [--out-dir DIR]" >&2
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

if [ -z "$OUT_DIR" ]; then
  echo "error: --out-dir must not be empty" >&2
  exit 2
fi

# Resolve the output directory to an absolute path.
case "$OUT_DIR" in
  /*) ;;
  *) OUT_DIR="$(pwd)/$OUT_DIR" ;;
esac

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
TMP_WORK="$(mktemp -d "$TMP_PARENT/package-android-aar.XXXXXX")"

# Locate the Android NDK.
PINNED_NDK_VERSION="29.0.14206865"
NDK_DIR=""

if [ -n "${ANDROID_NDK_HOME:-}" ]; then
  NDK_DIR="$ANDROID_NDK_HOME"
elif [ -n "${ANDROID_NDK_ROOT:-}" ]; then
  NDK_DIR="$ANDROID_NDK_ROOT"
elif [ -n "${ANDROID_HOME:-}" ] || [ -n "${ANDROID_SDK_ROOT:-}" ]; then
  SDK_DIR="${ANDROID_HOME:-$ANDROID_SDK_ROOT}"
  if [ -d "$SDK_DIR/ndk/$PINNED_NDK_VERSION" ]; then
    NDK_DIR="$SDK_DIR/ndk/$PINNED_NDK_VERSION"
  elif [ -f "$SDK_DIR/ndk/source.properties" ]; then
    NDK_DIR="$SDK_DIR/ndk"
  else
    echo "error: Android NDK $PINNED_NDK_VERSION not found under $SDK_DIR/ndk" >&2
    exit 1
  fi
else
  echo "error: no Android NDK found; set ANDROID_NDK_HOME or ANDROID_NDK_ROOT, or set ANDROID_HOME or ANDROID_SDK_ROOT" >&2
  exit 1
fi

if [ ! -d "$NDK_DIR" ]; then
  echo "error: Android NDK directory does not exist: $NDK_DIR" >&2
  exit 1
fi

NDK_PROPERTIES="$NDK_DIR/source.properties"
if [ ! -f "$NDK_PROPERTIES" ]; then
  echo "error: Android NDK source.properties not found at $NDK_PROPERTIES" >&2
  exit 1
fi

NDK_REVISION="$(awk -F= '/^Pkg.Revision[[:space:]]*=/ { gsub(/[[:space:]]/, "", $2); print $2; exit }' "$NDK_PROPERTIES")"
if [ -z "$NDK_REVISION" ]; then
  echo "error: could not determine Pkg.Revision from $NDK_PROPERTIES" >&2
  exit 1
fi
if [ "$NDK_REVISION" != "$PINNED_NDK_VERSION" ]; then
  echo "error: Android NDK version $NDK_REVISION does not match pinned version $PINNED_NDK_VERSION (NDK: $NDK_DIR)" >&2
  exit 1
fi

export ANDROID_NDK_HOME="$NDK_DIR"

# Require cargo-ndk.
if ! command -v cargo >/dev/null 2>&1; then
  echo "error: cargo not found in PATH; cargo-ndk is required" >&2
  exit 1
fi

if ! CARGO_NDK_VERSION_OUTPUT="$(cargo ndk --version 2>&1)"; then
  echo "error: cargo-ndk not found; 'cargo ndk --version' failed" >&2
  exit 1
fi

PINNED_CARGO_NDK_VERSION="4.1.2"
if ! printf '%s\n' "$CARGO_NDK_VERSION_OUTPUT" | grep -Eq '(^|[^0-9])4\.1\.2([^0-9]|$)'; then
  echo "error: cargo-ndk version does not match pinned version $PINNED_CARGO_NDK_VERSION (reported: $CARGO_NDK_VERSION_OUTPUT)" >&2
  exit 1
fi

# Build the release cdylib for the three ABIs.
JNI_DIR="$TMP_WORK/jni"
mkdir -p "$JNI_DIR"

# Ensure the Rust targets for the three ABIs are installed; otherwise
# cargo-ndk fails with E0463: can't find crate for `core`.
if command -v rustup >/dev/null 2>&1; then
  if ! rustup target add aarch64-linux-android armv7-linux-androideabi x86_64-linux-android >&2; then
    echo "error: failed to install Rust Android targets via rustup" >&2
    exit 1
  fi
else
  echo "error: rustup not found in PATH; required to install Android Rust targets" >&2
  exit 1
fi

echo "Building release cdylib for Android ABIs..." >&2
(cd "$CRATE_DIR" && cargo ndk -t arm64-v8a -t armeabi-v7a -t x86_64 --output-dir "$JNI_DIR" -- build --release --locked --lib) >&2

for abi in arm64-v8a armeabi-v7a x86_64; do
  if [ ! -f "$JNI_DIR/$abi/libsample_client_core.so" ]; then
    echo "error: expected library not found: $JNI_DIR/$abi/libsample_client_core.so" >&2
    exit 1
  fi
done

# Generate bindings.
BINDINGS_DIR="$TMP_WORK/bindings"
echo "Generating bindings..." >&2
"$SCRIPT_DIR/generate-bindings.sh" --out-dir "$BINDINGS_DIR" >&2

for expected in \
  "kotlin/uniffi/aid_mvvm_core/aid_mvvm_core.kt" \
  "kotlin/uniffi/aid_mvvm_router/aid_mvvm_router.kt" \
  "kotlin/uniffi/sample_client_core/sample_client_core.kt"
do
  if [ ! -f "$BINDINGS_DIR/$expected" ]; then
    echo "error: expected generated Kotlin file not found: $BINDINGS_DIR/$expected" >&2
    exit 1
  fi
done

# Compile the generated Kotlin sources.
if [ -z "${JNA_JAR:-}" ]; then
  echo "error: JNA_JAR environment variable is not set; it must point to an existing JNA jar" >&2
  exit 1
fi
if [ ! -f "$JNA_JAR" ]; then
  echo "error: JNA_JAR does not point to an existing file: $JNA_JAR" >&2
  exit 1
fi

if [ -n "${KOTLINC:-}" ]; then
  KOTLINC_BIN="$KOTLINC"
else
  KOTLINC_BIN="$(command -v kotlinc || true)"
  if [ -z "$KOTLINC_BIN" ]; then
    echo "error: kotlinc not found in PATH and KOTLINC is not set" >&2
    exit 1
  fi
fi

if [ ! -e "$KOTLINC_BIN" ]; then
  echo "error: kotlinc not found: $KOTLINC_BIN" >&2
  exit 1
fi

# Downloaded kotlinc distributions sometimes lose the executable bit,
# causing "Permission denied" when invoked directly.
if [ -f "$KOTLINC_BIN" ] && [ ! -x "$KOTLINC_BIN" ]; then
  chmod +x "$KOTLINC_BIN" 2>/dev/null || true
fi

if [ -x "$KOTLINC_BIN" ]; then
  KOTLINC_CMD=("$KOTLINC_BIN")
elif [ -f "$KOTLINC_BIN" ]; then
  # kotlinc is a shell-script launcher; run it via bash if the
  # executable bit cannot be restored.
  KOTLINC_CMD=(bash "$KOTLINC_BIN")
else
  echo "error: KOTLINC does not point to an executable: $KOTLINC_BIN" >&2
  exit 1
fi

mapfile -t KT_FILES < <(find "$BINDINGS_DIR/kotlin" -type f -name '*.kt' | sort)
if [ "${#KT_FILES[@]}" -eq 0 ]; then
  echo "error: no generated .kt files found under $BINDINGS_DIR/kotlin" >&2
  exit 1
fi

CLASSES_DIR="$TMP_WORK/classes"
mkdir -p "$CLASSES_DIR"

echo "Compiling Kotlin bindings..." >&2
"${KOTLINC_CMD[@]}" -cp "$JNA_JAR" -d "$CLASSES_DIR" "${KT_FILES[@]}" >&2

if [ -n "${JAVA_HOME:-}" ] && [ -x "$JAVA_HOME/bin/jar" ]; then
  JAR_BIN="$JAVA_HOME/bin/jar"
else
  JAR_BIN="$(command -v jar || true)"
  if [ -z "$JAR_BIN" ]; then
    echo "error: jar tool not found in PATH and not found under JAVA_HOME/bin" >&2
    exit 1
  fi
fi

# Assemble the AAR staging directory.
STAGING_DIR="$TMP_WORK/package-src"
mkdir -p "$STAGING_DIR/jni" "$STAGING_DIR/sources"

cat > "$STAGING_DIR/AndroidManifest.xml" <<'EOF'
<?xml version="1.0" encoding="utf-8"?>
<manifest xmlns:android="http://schemas.android.com/apk/res/android"
    package="com.aidmvvm.sampleclientcore">
    <uses-sdk android:minSdkVersion="24" />
</manifest>
EOF

"$JAR_BIN" cf "$STAGING_DIR/classes.jar" -C "$CLASSES_DIR" . >&2

cp -R -- "$JNI_DIR/." "$STAGING_DIR/jni/"
cp -R -- "$BINDINGS_DIR/kotlin/." "$STAGING_DIR/sources/"

: > "$STAGING_DIR/R.txt"

mkdir -p "$OUT_DIR"
FINAL_AAR="$OUT_DIR/sample-client-core-v$VERSION.aar"

echo "Packing AAR..." >&2
if command -v python3 >/dev/null 2>&1; then
  python3 - "$STAGING_DIR" "$FINAL_AAR" <<'PYEOF'
import os
import sys
import zipfile

staging_dir = sys.argv[1]
output_path = sys.argv[2]

with zipfile.ZipFile(output_path, "w", zipfile.ZIP_DEFLATED) as archive:
    for root, dirs, files in os.walk(staging_dir):
        dirs.sort()
        files.sort()
        rel_root = os.path.relpath(root, staging_dir)
        if rel_root != ".":
            archive.writestr(rel_root.replace(os.sep, "/") + "/", "")
        for name in files:
            full_path = os.path.join(root, name)
            arcname = os.path.relpath(full_path, staging_dir).replace(os.sep, "/")
            archive.write(full_path, arcname)
PYEOF
elif command -v zip >/dev/null 2>&1; then
  (cd "$STAGING_DIR" && zip -qr "$FINAL_AAR" .) >&2
else
  echo "error: neither python3 nor zip is available to create the AAR" >&2
  exit 1
fi

if [ ! -f "$FINAL_AAR" ]; then
  echo "error: expected AAR not found: $FINAL_AAR" >&2
  exit 1
fi

# Verify the AAR contents.
if command -v python3 >/dev/null 2>&1; then
  AAR_CONTENTS="$(python3 -c 'import sys, zipfile; print("\n".join(zipfile.ZipFile(sys.argv[1]).namelist()))' "$FINAL_AAR")"
elif command -v unzip >/dev/null 2>&1; then
  AAR_CONTENTS="$(unzip -l "$FINAL_AAR" | awk 'NR > 3 && NF { print $4 }' | grep -v '^$' || true)"
else
  echo "error: neither python3 nor unzip is available to verify the AAR" >&2
  exit 1
fi

for expected in \
  "AndroidManifest.xml" \
  "classes.jar" \
  "jni/arm64-v8a/libsample_client_core.so" \
  "jni/armeabi-v7a/libsample_client_core.so" \
  "jni/x86_64/libsample_client_core.so"; do
  if ! printf '%s\n' "$AAR_CONTENTS" | grep -qxF "$expected"; then
    echo "error: AAR $FINAL_AAR does not contain $expected" >&2
    exit 1
  fi
done

if ! printf '%s\n' "$AAR_CONTENTS" | grep -q '^sources/'; then
  echo "error: AAR $FINAL_AAR does not contain any file under sources/" >&2
  exit 1
fi

echo "$FINAL_AAR"
