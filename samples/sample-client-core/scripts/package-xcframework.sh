#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
CRATE_DIR="$(cd "$SCRIPT_DIR/.." && pwd)"
OUT_DIR="$CRATE_DIR/generated/xcframework"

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

# This script requires macOS-only tools (xcodebuild, lipo, ditto).
if [ "$(uname -s)" != "Darwin" ]; then
  echo "error: this script must run on macOS (Darwin); xcodebuild and lipo are required" >&2
  exit 1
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

# Create a private work directory and remove it on exit.
TMP_PARENT="${TMPDIR:-}"
if [ -z "$TMP_PARENT" ]; then
  TMP_PARENT="$HOME/.cache"
fi
mkdir -p "$TMP_PARENT"
TMP_WORK="$(mktemp -d "$TMP_PARENT/package-xcframework.XXXXXX")"

cleanup() {
  if [ -n "${TMP_WORK:-}" ] && [ -d "$TMP_WORK" ]; then
    rm -rf "$TMP_WORK"
  fi
}
trap cleanup EXIT

TARGET_DIR="${CARGO_TARGET_DIR:-$CRATE_DIR/target}"

# Ensure the Rust targets are installed when rustup is available.
TARGETS=(
  aarch64-apple-ios
  aarch64-apple-ios-sim
  x86_64-apple-ios
  aarch64-apple-darwin
  x86_64-apple-darwin
)
if command -v rustup >/dev/null 2>&1; then
  if ! rustup target add "${TARGETS[@]}" >&2; then
    echo "error: failed to install Rust Apple targets via rustup" >&2
    exit 1
  fi
fi

# Build the release static library for each Apple target.
for target in "${TARGETS[@]}"; do
  echo "Building static library for $target..." >&2
  if ! cargo rustc --manifest-path "$CRATE_DIR/Cargo.toml" --lib --locked --release --target "$target" --crate-type staticlib >&2; then
    echo "error: failed to build static library for $target" >&2
    exit 1
  fi
  if [ ! -f "$TARGET_DIR/$target/release/libsample_client_core.a" ]; then
    echo "error: expected static library not found: $TARGET_DIR/$target/release/libsample_client_core.a" >&2
    exit 1
  fi
done

# Combine architectures with lipo into one library per platform slice.
SLICES_DIR="$TMP_WORK/slices"
mkdir -p "$SLICES_DIR"

IOS_LIB="$SLICES_DIR/libsample_client_core-ios.a"
SIM_LIB="$SLICES_DIR/libsample_client_core-ios-sim.a"
MACOS_LIB="$SLICES_DIR/libsample_client_core-macos.a"

echo "Combining architectures with lipo..." >&2
lipo -create -output "$IOS_LIB" \
  "$TARGET_DIR/aarch64-apple-ios/release/libsample_client_core.a" >&2

lipo -create -output "$SIM_LIB" \
  "$TARGET_DIR/aarch64-apple-ios-sim/release/libsample_client_core.a" \
  "$TARGET_DIR/x86_64-apple-ios/release/libsample_client_core.a" >&2

lipo -create -output "$MACOS_LIB" \
  "$TARGET_DIR/aarch64-apple-darwin/release/libsample_client_core.a" \
  "$TARGET_DIR/x86_64-apple-darwin/release/libsample_client_core.a" >&2

for lib in "$IOS_LIB" "$SIM_LIB" "$MACOS_LIB"; do
  if [ ! -f "$lib" ]; then
    echo "error: expected combined library not found: $lib" >&2
    exit 1
  fi
done

# Generate bindings into the work directory.
BINDINGS_DIR="$TMP_WORK/bindings"
echo "Generating bindings..." >&2
"$SCRIPT_DIR/generate-bindings.sh" --out-dir "$BINDINGS_DIR" >&2

# Locate the generated Swift sources, FFI headers, and modulemaps.
SWIFT_FILES=()
while IFS= read -r file; do
  SWIFT_FILES+=("$file")
done < <(find "$BINDINGS_DIR" -type f -name '*.swift' | sort)
if [ "${#SWIFT_FILES[@]}" -eq 0 ]; then
  echo "error: no generated .swift files found under $BINDINGS_DIR" >&2
  exit 1
fi

if ! find "$BINDINGS_DIR" -type f -name 'sample_client_core.swift' -print -quit | grep -q .; then
  echo "error: expected generated Swift file sample_client_core.swift not found under $BINDINGS_DIR" >&2
  exit 1
fi

HEADER_FILES=()
while IFS= read -r file; do
  HEADER_FILES+=("$file")
done < <(find "$BINDINGS_DIR" -type f -name '*FFI.h' | sort)
if [ "${#HEADER_FILES[@]}" -eq 0 ]; then
  echo "error: no generated *FFI.h files found under $BINDINGS_DIR" >&2
  exit 1
fi

MODELMAP_FILES=()
while IFS= read -r file; do
  MODELMAP_FILES+=("$file")
done < <(find "$BINDINGS_DIR" -type f -name '*FFI.modulemap' | sort)
if [ "${#MODELMAP_FILES[@]}" -eq 0 ]; then
  echo "error: no generated *FFI.modulemap files found under $BINDINGS_DIR" >&2
  exit 1
fi

# Put every generated header and modulemap into one Headers directory.
# Keep each modulemap as its own file, and also combine them into
# module.modulemap, which is the file an XCFramework loads. The
# generated modulemaps have no trailing newline, so write a newline
# after each one in the combined file.
HEADERS_DIR="$TMP_WORK/Headers"
mkdir -p "$HEADERS_DIR"
for file in "${HEADER_FILES[@]}" "${MODELMAP_FILES[@]}"; do
  cp -- "$file" "$HEADERS_DIR/"
done
: > "$HEADERS_DIR/module.modulemap"
for file in "${MODELMAP_FILES[@]}"; do
  cat -- "$file" >> "$HEADERS_DIR/module.modulemap"
  printf '\n' >> "$HEADERS_DIR/module.modulemap"
done

# Create the XCFramework.
XC_FRAMEWORK="$TMP_WORK/sample_client_core.xcframework"
echo "Creating XCFramework..." >&2
xcodebuild -create-xcframework \
  -library "$IOS_LIB" -headers "$HEADERS_DIR" \
  -library "$SIM_LIB" -headers "$HEADERS_DIR" \
  -library "$MACOS_LIB" -headers "$HEADERS_DIR" \
  -output "$XC_FRAMEWORK" >&2

if [ ! -d "$XC_FRAMEWORK" ]; then
  echo "error: expected XCFramework not found: $XC_FRAMEWORK" >&2
  exit 1
fi

mkdir -p "$OUT_DIR"
FINAL_ZIP="$OUT_DIR/sample-client-core-v$VERSION.xcframework.zip"
CHECKSUM_FILE="$OUT_DIR/sample-client-core-v$VERSION.xcframework.checksum"

# Zip the XCFramework, keeping the .xcframework directory at the top level.
echo "Packing XCFramework zip..." >&2
if command -v ditto >/dev/null 2>&1; then
  (cd "$TMP_WORK" && ditto -c -k --keepParent sample_client_core.xcframework "$FINAL_ZIP") >&2
elif command -v zip >/dev/null 2>&1; then
  (cd "$TMP_WORK" && zip -qry "$FINAL_ZIP" sample_client_core.xcframework) >&2
else
  echo "error: neither ditto nor zip is available to create the XCFramework zip" >&2
  exit 1
fi

if [ ! -f "$FINAL_ZIP" ]; then
  echo "error: expected XCFramework zip not found: $FINAL_ZIP" >&2
  exit 1
fi

# Compute the SwiftPM checksum.
echo "Computing SwiftPM checksum..." >&2
CHECKSUM="$(swift package compute-checksum "$FINAL_ZIP")"
if [ -z "$CHECKSUM" ]; then
  echo "error: swift package compute-checksum returned an empty checksum" >&2
  exit 1
fi
printf '%s\n' "$CHECKSUM" > "$CHECKSUM_FILE"

# Create a local Swift package that consumes the XCFramework.
# The directory name must match the package name declared in Package.swift,
# because SwiftPM derives a local package identity from its directory name.
SWIFT_PKG_DIR="$OUT_DIR/sample-client-core"
SWIFT_SOURCES_DIR="$SWIFT_PKG_DIR/Sources/SampleClientCore"
mkdir -p "$SWIFT_SOURCES_DIR"

# Copy the XCFramework into the package so the local binary target path
# below is valid.
cp -R -- "$XC_FRAMEWORK" "$SWIFT_PKG_DIR/sample_client_core.xcframework"

for file in "${SWIFT_FILES[@]}"; do
  cp -- "$file" "$SWIFT_SOURCES_DIR/"
done

cat > "$SWIFT_PKG_DIR/Package.swift" <<EOF
// swift-tools-version: 5.9
import PackageDescription

let package = Package(
    name: "sample-client-core",
    platforms: [
        .iOS(.v16),
        .macOS(.v13)
    ],
    products: [
        .library(
            name: "SampleClientCore",
            targets: ["SampleClientCore"]
        )
    ],
    targets: [
        .binaryTarget(
            name: "sample_client_coreFFI",
            path: "sample_client_core.xcframework"
        ),
        .target(
            name: "SampleClientCore",
            dependencies: ["sample_client_coreFFI"],
            path: "Sources/SampleClientCore"
        )
    ]
)
EOF

# Manifest snippet showing the remote binary target.
REMOTE_URL="https://github.com/aid-mvvm/aid-mvvm/releases/download/v$VERSION/sample-client-core-v$VERSION.xcframework.zip"
cat > "$OUT_DIR/Package.swift.snippet" <<EOF
// swift-tools-version: 5.9
import PackageDescription

let package = Package(
    name: "sample-client-core",
    platforms: [
        .iOS(.v16),
        .macOS(.v13)
    ],
    products: [
        .library(
            name: "SampleClientCore",
            targets: ["SampleClientCore"]
        )
    ],
    targets: [
        .binaryTarget(
            name: "sample_client_coreFFI",
            url: "$REMOTE_URL",
            checksum: "$CHECKSUM"
        ),
        .target(
            name: "SampleClientCore",
            dependencies: ["sample_client_coreFFI"],
            path: "Sources/SampleClientCore"
        )
    ]
)
EOF

# Create the Swift package archive with the remote binary target.
SWIFT_ZIP="$OUT_DIR/sample-client-core-v$VERSION-swift.zip"
REMOTE_PKG_DIR="$TMP_WORK/swift-package-remote"
REMOTE_SOURCES_DIR="$REMOTE_PKG_DIR/Sources/SampleClientCore"
mkdir -p "$REMOTE_SOURCES_DIR"
for file in "${SWIFT_FILES[@]}"; do
  cp -- "$file" "$REMOTE_SOURCES_DIR/"
done
cp -- "$OUT_DIR/Package.swift.snippet" "$REMOTE_PKG_DIR/Package.swift"

echo "Packing Swift package zip..." >&2
if command -v zip >/dev/null 2>&1; then
  (cd "$REMOTE_PKG_DIR" && zip -qry "$SWIFT_ZIP" Package.swift Sources) >&2
elif command -v python3 >/dev/null 2>&1; then
  python3 - "$REMOTE_PKG_DIR" "$SWIFT_ZIP" <<'PYEOF'
import os
import sys
import zipfile

staging_dir = sys.argv[1]
output_path = sys.argv[2]

with zipfile.ZipFile(output_path, "w", zipfile.ZIP_DEFLATED) as archive:
    for root, dirs, files in os.walk(staging_dir):
        dirs.sort()
        files.sort()
        for name in files:
            full_path = os.path.join(root, name)
            arcname = os.path.relpath(full_path, staging_dir).replace(os.sep, "/")
            archive.write(full_path, arcname)
PYEOF
else
  echo "error: neither zip nor python3 is available to create the Swift package zip" >&2
  exit 1
fi

if [ ! -f "$SWIFT_ZIP" ]; then
  echo "error: expected Swift package zip not found: $SWIFT_ZIP" >&2
  exit 1
fi

# Verify the XCFramework zip lists the xcframework and the checksum is non-empty.
if command -v python3 >/dev/null 2>&1; then
  ZIP_CONTENTS="$(python3 -c 'import sys, zipfile; print("\n".join(zipfile.ZipFile(sys.argv[1]).namelist()))' "$FINAL_ZIP")"
elif command -v unzip >/dev/null 2>&1; then
  ZIP_CONTENTS="$(unzip -l "$FINAL_ZIP" | awk 'NR > 3 && NF { print $4 }' | grep -v '^$' || true)"
else
  echo "error: neither python3 nor unzip is available to verify the XCFramework zip" >&2
  exit 1
fi

if ! printf '%s\n' "$ZIP_CONTENTS" | grep -q '^sample_client_core\.xcframework/'; then
  echo "error: XCFramework zip $FINAL_ZIP does not contain sample_client_core.xcframework/" >&2
  exit 1
fi

if [ ! -s "$CHECKSUM_FILE" ]; then
  echo "error: checksum file is empty: $CHECKSUM_FILE" >&2
  exit 1
fi

echo "$FINAL_ZIP"
