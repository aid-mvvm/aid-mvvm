#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
AID_MVVM_UPDATE_GOLDENS=1 cargo test -p aid-mvvm-core --test golden_sequences -- --ignored --exact update_golden_fixtures --nocapture
AID_MVVM_UPDATE_GOLDENS=1 cargo test -p aid-mvvm-router --test golden_sequences -- --ignored --exact update_golden_fixtures --nocapture
