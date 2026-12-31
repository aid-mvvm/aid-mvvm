#!/usr/bin/env python3
"""Compare recorded conformance sequences against a golden sequence."""

import json
import sys
from pathlib import Path

_MISSING = object()


def _load_json(path):
    with open(path, encoding="utf-8") as handle:
        return json.load(handle)


def _format(value):
    if value is _MISSING:
        return "<missing>"
    return json.dumps(value, sort_keys=True)


def _compare_value(differences, file, step_index, label, field_path, expected, actual):
    if expected != actual:
        differences.append(
            f"{file}: step {step_index} ({label}): {field_path} differs: "
            f"expected {_format(expected)}, actual {_format(actual)}"
        )


def _compare_expected(differences, file, step_index, label, expected, actual):
    if not isinstance(expected, dict) or not isinstance(actual, dict):
        _compare_value(differences, file, step_index, label, "expected", expected, actual)
        return
    for field in ("state", "effects", "navigation", "ignored", "queued"):
        _compare_value(
            differences,
            file,
            step_index,
            label,
            f"expected.{field}",
            expected.get(field, _MISSING),
            actual.get(field, _MISSING),
        )
    _compare_value(
        differences,
        file,
        step_index,
        label,
        "expected.cancelled_effects",
        expected.get("cancelled_effects", []),
        actual.get("cancelled_effects", []),
    )
    _compare_value(
        differences,
        file,
        step_index,
        label,
        "expected.error",
        expected.get("error", _MISSING),
        actual.get("error", _MISSING),
    )


def compare(golden_path, recorded_paths):
    """Return a list of difference descriptions; empty when all match.

    Raises OSError or ValueError for unreadable or invalid JSON.
    """
    golden = _load_json(golden_path)
    if not isinstance(golden, dict):
        raise ValueError(f"{golden_path}: top-level JSON value is not an object")
    differences = []
    for recorded_path in recorded_paths:
        recorded = _load_json(recorded_path)
        if not isinstance(recorded, dict):
            differences.append(f"{recorded_path}: top-level JSON value is not an object")
            continue
        for field in ("schema_version", "name", "config", "initial_state", "initial_navigation"):
            _compare_value(
                differences, recorded_path, None, None, field, golden.get(field, _MISSING), recorded.get(field, _MISSING)
            )
        golden_steps = golden.get("steps", _MISSING)
        recorded_steps = recorded.get("steps", _MISSING)
        if golden_steps is _MISSING or recorded_steps is _MISSING or not isinstance(golden_steps, list) or not isinstance(recorded_steps, list):
            _compare_value(differences, recorded_path, None, None, "steps", golden_steps, recorded_steps)
            continue
        if len(golden_steps) != len(recorded_steps):
            differences.append(
                f"{recorded_path}: steps count differs: expected {len(golden_steps)}, actual {len(recorded_steps)}"
            )
        for index, (golden_step, recorded_step) in enumerate(zip(golden_steps, recorded_steps)):
            if not isinstance(golden_step, dict) or not isinstance(recorded_step, dict):
                _compare_value(differences, recorded_path, index, None, "step", golden_step, recorded_step)
                continue
            label = golden_step.get("label", recorded_step.get("label"))
            _compare_value(differences, recorded_path, index, label, "label", golden_step.get("label", _MISSING), recorded_step.get("label", _MISSING))
            _compare_value(differences, recorded_path, index, label, "input", golden_step.get("input", _MISSING), recorded_step.get("input", _MISSING))
            _compare_expected(differences, recorded_path, index, label, golden_step.get("expected", _MISSING), recorded_step.get("expected", _MISSING))
    return differences


def main(argv=None):
    args = list(sys.argv[1:] if argv is None else argv)
    if len(args) < 2:
        print("usage: compare_conformance.py <golden.json> <recorded.json> [<recorded.json> ...]", file=sys.stderr)
        return 2
    try:
        differences = compare(args[0], args[1:])
    except (OSError, ValueError) as error:
        print(f"error: {error}", file=sys.stderr)
        return 2
    if differences:
        for difference in differences:
            print(difference, file=sys.stderr)
        return 1
    print(f"ok: {len(args) - 1} recording(s) match {args[0]}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
