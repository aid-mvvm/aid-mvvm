#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."

if [[ $# -gt 1 ]]; then
    echo "Usage: $0 [core|router]" >&2
    exit 2
fi

update_core() {
    AID_MVVM_UPDATE_GOLDENS=1 cargo test -p aid-mvvm-core --test golden_sequences -- --ignored --exact update_golden_fixtures --nocapture
}

update_router() {
    AID_MVVM_UPDATE_GOLDENS=1 cargo test -p aid-mvvm-router --test golden_sequences -- --ignored --exact update_golden_fixtures --nocapture
}

case "${1:-}" in
    "")
        update_core
        update_router
        ;;
    core)
        update_core
        ;;
    router)
        update_router
        ;;
    *)
        echo "Usage: $0 [core|router]" >&2
        exit 2
        ;;
esac
