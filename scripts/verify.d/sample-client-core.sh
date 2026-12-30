#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
CRATE="$ROOT/samples/sample-client-core"
TMP_OUT="$(mktemp -d)"
trap 'rm -rf "$TMP_OUT"' EXIT

cargo fmt --manifest-path "$CRATE/Cargo.toml" --check
cargo clippy --manifest-path "$CRATE/Cargo.toml" --all-targets --all-features --locked -- -D warnings
cargo build --manifest-path "$CRATE/Cargo.toml" --lib --locked
cargo test --manifest-path "$CRATE/Cargo.toml" --locked
"$CRATE/scripts/generate-bindings.sh" --out-dir "$TMP_OUT"
