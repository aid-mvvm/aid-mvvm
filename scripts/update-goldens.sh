#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."

if [[ $# -gt 1 ]]; then
    echo "Usage: $0 [core|router|items|demo]" >&2
    exit 2
fi

update_core() {
    AID_MVVM_UPDATE_GOLDENS=1 cargo test -p aid-mvvm-core --test golden_sequences -- --ignored --exact update_golden_fixtures --nocapture
}

update_router() {
    AID_MVVM_UPDATE_GOLDENS=1 cargo test -p aid-mvvm-router --test golden_sequences -- --ignored --exact update_golden_fixtures --nocapture
    AID_MVVM_UPDATE_GOLDENS=1 cargo test -p aid-mvvm-router --test tab_workspace_golden -- --ignored --exact update_golden_fixtures --nocapture
    AID_MVVM_UPDATE_GOLDENS=1 cargo test -p aid-mvvm-router --test transition_conformance -- --ignored --exact update_transition_conformance_fixture --nocapture
}

update_items() {
    AID_MVVM_UPDATE_GOLDENS=1 cargo test --manifest-path samples/sample-client-core/Cargo.toml --locked --lib -- --ignored update_items_golden_fixtures --nocapture
}

update_demo() {
    AID_MVVM_UPDATE_GOLDENS=1 cargo test --manifest-path samples/sample-client-core/Cargo.toml --locked --test demo_tour_replay -- --ignored --exact update_demo_golden_fixtures --nocapture
}

case "${1:-}" in
    "")
        update_core
        update_router
        update_items
        update_demo
        ;;
    core)
        update_core
        ;;
    router)
        update_router
        ;;
    items)
        update_items
        ;;
    demo)
        update_demo
        ;;
    *)
        echo "Usage: $0 [core|router|items|demo]" >&2
        exit 2
        ;;
esac
