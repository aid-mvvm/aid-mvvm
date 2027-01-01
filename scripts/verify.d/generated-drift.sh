#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "${BASH_SOURCE[0]}")/../.." || exit 1

exec cargo run --locked -p aid-mvvm-generate -- check --manifest samples/sample-client-core/generation.toml
