#!/usr/bin/env bash
set -euo pipefail

status=0
output="$(python3 -B -m unittest discover -s scripts -p test_build_source_release.py -v 2>&1)" || status=$?
printf '%s\n' "$output"
if [[ "$status" -ne 0 ]]; then
  exit "$status"
fi
if printf '%s\n' "$output" | grep -qE 'skipped=[1-9][0-9]*|[^a-zA-Z]skipped'; then
  echo "error: release unit tests were skipped" >&2
  exit 1
fi
