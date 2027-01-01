#!/usr/bin/env bash
set -euo pipefail

usage() {
  echo "Usage: $0 OUT_DIR" >&2
}

if [ $# -ne 1 ]; then
  echo "error: exactly one argument (OUT_DIR) is required" >&2
  usage
  exit 2
fi

OUT_DIR="$1"

if [ -z "$OUT_DIR" ]; then
  echo "error: OUT_DIR must not be empty" >&2
  usage
  exit 2
fi

# Resolve OUT_DIR to an absolute path.
case "$OUT_DIR" in
  /*) ;;
  *) OUT_DIR="$(pwd)/$OUT_DIR" ;;
esac

if [ "$(uname -s)" != "Darwin" ]; then
  echo "error: this script must run on macOS (Darwin); swift is required" >&2
  exit 1
fi

if ! command -v swift >/dev/null 2>&1; then
  echo "error: swift not found on PATH" >&2
  exit 1
fi

if [ ! -f "$OUT_DIR/sample-client-core/Package.swift" ]; then
  echo "error: expected Swift package manifest not found: $OUT_DIR/sample-client-core/Package.swift" >&2
  exit 1
fi

# Create a private work directory and remove it on exit.
TMP_PARENT="${TMPDIR:-}"
if [ -z "$TMP_PARENT" ]; then
  TMP_PARENT="$HOME/.cache"
fi
mkdir -p "$TMP_PARENT"
TMP_WORK="$(mktemp -d "$TMP_PARENT/check-xcframework.XXXXXX")"

cleanup() {
  if [ -n "${TMP_WORK:-}" ] && [ -d "$TMP_WORK" ]; then
    rm -rf "$TMP_WORK"
  fi
}
trap cleanup EXIT

# Copy the generated package (including the XCFramework inside it)
# into the work directory, keeping the directory name that matches
# the package name declared in its Package.swift.
COPIED_PKG_DIR="$TMP_WORK/sample-client-core"
cp -R -- "$OUT_DIR/sample-client-core" "$COPIED_PKG_DIR"

if [ ! -f "$COPIED_PKG_DIR/Package.swift" ]; then
  echo "error: copied Swift package manifest not found: $COPIED_PKG_DIR/Package.swift" >&2
  exit 1
fi

echo "Building copied Swift package..." >&2
if ! (cd "$COPIED_PKG_DIR" && swift build) >&2; then
  echo "error: swift build failed for the copied Swift package" >&2
  exit 1
fi

# Create a separate consumer package that depends on the copied package by path.
CONSUMER_DIR="$TMP_WORK/consumer"
CONSUMER_SOURCES_DIR="$CONSUMER_DIR/Sources/ConsumerApp"
mkdir -p "$CONSUMER_SOURCES_DIR"

cat > "$CONSUMER_DIR/Package.swift" <<'EOF'
// swift-tools-version: 5.9
import PackageDescription

let package = Package(
    name: "consumer",
    platforms: [
        .iOS(.v16),
        .macOS(.v13)
    ],
    dependencies: [
        .package(path: "../sample-client-core")
    ],
    targets: [
        .executableTarget(
            name: "ConsumerApp",
            dependencies: [
                .product(name: "SampleClientCore", package: "sample-client-core")
            ],
            path: "Sources/ConsumerApp"
        )
    ]
)
EOF

cat > "$CONSUMER_SOURCES_DIR/main.swift" <<'EOF'
import SampleClientCore

print("SampleApp: \(SampleApp.self)")
EOF

echo "Building consumer package..." >&2
if ! (cd "$CONSUMER_DIR" && swift build) >&2; then
  echo "error: swift build failed for the consumer package" >&2
  exit 1
fi

echo "check-xcframework: OK - $OUT_DIR/sample-client-core builds and is consumable" >&2
