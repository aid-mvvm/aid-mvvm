#!/usr/bin/env python3
"""Replay the transition conformance fixture through generated Python UniFFI bindings."""

import argparse
import json
import sys
from pathlib import Path


def default_fixture_path():
    return (
        Path(__file__).resolve().parents[3]
        / "crates"
        / "aid-mvvm-router"
        / "fixtures"
        / "transitions"
        / "navigation_transitions.json"
    )


def main(argv=None):
    parser = argparse.ArgumentParser()
    parser.add_argument("--bindings-dir", required=True)
    parser.add_argument("fixture", nargs="?", default=None)
    args = parser.parse_args(argv)

    fixture_path = Path(args.fixture) if args.fixture else default_fixture_path()
    try:
        sys.path.insert(0, args.bindings_dir)
        from python import aid_mvvm_router

        fixture_json = fixture_path.read_text(encoding="utf-8")
        # UniFFI Python bindings raise on Err and return the JSON string on Ok.
        result = aid_mvvm_router.replay_transition_conformance_json(fixture_json)
        parsed = json.loads(result)
        if not parsed.get("ok"):
            raise ValueError(f"transition replay did not report ok: {result}")
        print(f"ok: transition conformance replay passed for {parsed.get('cases')} case(s)")
        return 0
    except Exception as error:
        print(f"error: transition replay failed: {error}", file=sys.stderr)
        return 1


if __name__ == "__main__":
    sys.exit(main())
