#!/usr/bin/env bash
set -uo pipefail

cd "$(dirname "${BASH_SOURCE[0]}")/.." || exit 1

export NO_COLOR=1
export FORCE_COLOR=0

if ! command -v python3 >/dev/null 2>&1; then
  echo "error: python3 is required to parse cargo JSON output" >&2
  exit 1
fi

FAST=0
PKG=""

usage() {
  echo "Usage: $0 [--fast] [-p|--package <crate>]" >&2
}

while [ $# -gt 0 ]; do
  case "$1" in
    --fast)
      FAST=1
      shift
      ;;
    -p|--package)
      if [ $# -lt 2 ]; then
        echo "error: $1 requires a package name" >&2
        usage
        exit 2
      fi
      PKG="$2"
      shift 2
      ;;
    -p=*)
      PKG="${1#-p=}"
      shift
      ;;
    --package=*)
      PKG="${1#--package=}"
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

if [ "$FAST" -eq 1 ] && [ -z "$PKG" ]; then
  echo "error: --fast requires -p <crate>" >&2
  usage
  exit 2
fi

OVERALL=0
TMPDIR_WORK="$(mktemp -d)"
trap 'rm -rf "$TMPDIR_WORK"' EXIT
DIAG_FILE="$TMPDIR_WORK/all-diagnostics.jsonl"
: > "$DIAG_FILE"

parse_json() {
  local input_file="$1"
  local tool="$2"
  python3 - "$input_file" "$tool" <<'PY'
import json
import sys

input_file = sys.argv[1]
tool = sys.argv[2]

diagnostics = []
seen = set()

def priority(diag):
    code = diag.get("code") or ""
    if code.startswith("clippy::"):
        return 4
    if diag.get("level") == "error" and diag.get("target_kind") == "test-failure":
        return 3
    if diag.get("level") == "warning":
        return 5
    kind = diag.get("target_kind") or ""
    if kind == "lib":
        return 0
    if kind == "bin":
        return 1
    if kind == "test":
        return 2
    return 3

def add(diag):
    key = json.dumps(diag, sort_keys=True)
    if key not in seen:
        seen.add(key)
        diagnostics.append(diag)

try:
    with open(input_file, encoding="utf-8", errors="replace") as handle:
        lines = handle.readlines()
except OSError as exc:
    print(json.dumps({
        "level": "error",
        "code": None,
        "file": None,
        "line": None,
        "col": None,
        "target_kind": None,
        "notes": [str(exc)],
        "suggestion_applicability": None,
        "locations": [],
        "tool": tool,
    }))
    sys.exit(0)

for line in lines:
    line = line.strip()
    if not line.startswith("{"):
        continue
    try:
        obj = json.loads(line)
    except json.JSONDecodeError:
        continue

    if obj.get("reason") == "compiler-message":
        message = obj.get("message") or {}
        target = obj.get("target") or {}
        kinds = target.get("kind") or []
        target_kind = kinds[0] if kinds else None
        code_obj = message.get("code") or {}
        code = code_obj.get("code")
        spans = message.get("spans") or []
        primary = next((span for span in spans if span.get("is_primary")), spans[0] if spans else {})
        first = primary
        suggestion_applicability = None
        for span in spans:
            if span.get("suggestion_applicability") is not None:
                suggestion_applicability = span.get("suggestion_applicability")
                break
        if suggestion_applicability is None:
            stack = list(message.get("children") or [])
            while stack:
                child = stack.pop(0)
                if not isinstance(child, dict):
                    continue
                if child.get("suggestion_applicability") is not None:
                    suggestion_applicability = child.get("suggestion_applicability")
                    break
                for child_span in child.get("spans") or []:
                    if child_span.get("suggestion_applicability") is not None:
                        suggestion_applicability = child_span.get("suggestion_applicability")
                        break
                if suggestion_applicability is not None:
                    break
                stack.extend(child.get("children") or [])
        locations = []
        notes = []
        seen_locations = set()
        for span in spans:
            location = {
                "file": span.get("file_name"),
                "line": span.get("line_start"),
                "col": span.get("column_start"),
                "end_line": span.get("line_end"),
                "end_col": span.get("column_end"),
                "label": span.get("label"),
            }
            location_key = json.dumps(location, sort_keys=True)
            if location_key not in seen_locations:
                seen_locations.add(location_key)
                locations.append(location)
            if span.get("label"):
                notes.append(span["label"])
        is_clippy = bool(code and code.startswith("clippy::"))
        level = message.get("level")
        if level not in ("error", "warning", "error: internal compiler error"):
            continue
        add({
            "level": level,
            "code": code,
            "message": message.get("message"),
            "file": first.get("file_name"),
            "line": first.get("line_start"),
            "col": first.get("column_start"),
            "target_kind": target_kind,
            "notes": notes,
            "suggestion_applicability": suggestion_applicability,
            "locations": locations,
            "tool": "clippy" if is_clippy else "rustc",
        })
    elif obj.get("reason") == "test-suite" and obj.get("status") == "failed":
        add({
            "level": "error",
            "code": "test_failed",
            "message": None,
            "file": None,
            "line": None,
            "col": None,
            "target_kind": "test-failure",
            "notes": [obj.get("test") or ""],
            "suggestion_applicability": None,
            "locations": [],
            "tool": "test",
        })
    elif obj.get("type") == "test" and obj.get("event") == "failed":
        add({
            "level": "error",
            "code": "test_failed",
            "message": None,
            "file": None,
            "line": None,
            "col": None,
            "target_kind": "test-failure",
            "notes": [obj.get("name") or ""],
            "suggestion_applicability": None,
            "locations": [],
            "tool": "test",
        })


import re
failed_tests = []
panic_locations = {}
panic_messages = {}
current_test = None
capture_name = None
capture_lines = []

def flush_capture():
    global capture_name, capture_lines
    if capture_name is not None and capture_lines:
        panic_messages[capture_name] = "\n".join(capture_lines)
    capture_name = None
    capture_lines = []

for line in lines:
    stripped = line.strip()
    if capture_name is not None:
        if (
            not stripped
            or stripped.startswith("note:")
            or stripped == "failures:"
            or re.match(r"---- .+ (stdout|stderr) ----$", stripped)
            or re.match(r"test .+ \.\.\.", stripped)
        ):
            flush_capture()
            # Fall through to process this line as a new section/header.
        else:
            capture_lines.append(stripped)
            continue
    match = re.match(r"test (.+) \.\.\. FAILED$", stripped)
    if match:
        failed_tests.append(match.group(1))
        continue
    match = re.match(r"---- (.+) stdout ----$", stripped)
    if match:
        current_test = match.group(1)
        continue
    match = re.search(r"panicked at ([^:]+):(\d+):(\d+):(.*)$", stripped)
    if match and current_test:
        panic_locations[current_test] = (match.group(1), int(match.group(2)), int(match.group(3)))
        capture_name = current_test
        capture_lines = [match.group(4).strip()] if match.group(4).strip() else []
        continue
    if current_test and stripped.startswith("Error:"):
        capture_name = current_test
        capture_lines = [stripped[len("Error:"):].strip()] if stripped[len("Error:"):].strip() else []
        continue
flush_capture()

for name in failed_tests:
    file_name, line_no, col_no = panic_locations.get(name, (None, None, None))
    locations = []
    if file_name is not None:
        locations.append({
            "file": file_name,
            "line": line_no,
            "col": col_no,
            "end_line": line_no,
            "end_col": col_no,
            "label": name,
        })
    add({
        "level": "error",
        "code": "test_failed",
        "message": panic_messages.get(name),
        "file": file_name,
        "line": line_no,
        "col": col_no,
        "target_kind": "test-failure",
        "notes": [name],
        "suggestion_applicability": None,
        "locations": locations,
        "tool": "test",
    })

diagnostics.sort(key=priority)
for diag in diagnostics:
    print(json.dumps(diag))
PY
}

summary() {
  local name="$1"
  local status="$2"
  echo "[verify] $name: $status"
  if [ "$status" != "passed" ] && [ "$status" != "skipped" ]; then
    OVERALL=1
  fi
}

# fmt: never rewrite files, always --check.
if [ "$FAST" -eq 1 ]; then
  if cargo fmt --check -p "$PKG" >"$TMPDIR_WORK/fmt.log" 2>&1; then
    summary "fmt" "passed"
  else
    cat "$TMPDIR_WORK/fmt.log"
    summary "fmt" "failed"
  fi
else
  if cargo fmt --all --check >"$TMPDIR_WORK/fmt.log" 2>&1; then
    summary "fmt" "passed"
  else
    cat "$TMPDIR_WORK/fmt.log"
    summary "fmt" "failed"
  fi
fi

# clippy
if [ "$FAST" -eq 1 ]; then
  if cargo clippy --all-targets -p "$PKG" --locked --message-format=json -- -D warnings >"$TMPDIR_WORK/clippy.json" 2>"$TMPDIR_WORK/clippy.err"; then
    parse_json "$TMPDIR_WORK/clippy.json" "clippy" >"$TMPDIR_WORK/clippy.diag"
    cat "$TMPDIR_WORK/clippy.diag" >> "$DIAG_FILE"
    summary "clippy" "passed"
  else
    parse_json "$TMPDIR_WORK/clippy.json" "clippy" >"$TMPDIR_WORK/clippy.diag"
    if [ -s "$TMPDIR_WORK/clippy.diag" ]; then
      cat "$TMPDIR_WORK/clippy.diag" >> "$DIAG_FILE"
    else
      cat "$TMPDIR_WORK/clippy.err" >&2
    fi
    summary "clippy" "failed"
  fi
else
  if cargo clippy --all-targets --locked --message-format=json -- -D warnings >"$TMPDIR_WORK/clippy.json" 2>"$TMPDIR_WORK/clippy.err"; then
    parse_json "$TMPDIR_WORK/clippy.json" "clippy" >"$TMPDIR_WORK/clippy.diag"
    cat "$TMPDIR_WORK/clippy.diag" >> "$DIAG_FILE"
    summary "clippy" "passed"
  else
    parse_json "$TMPDIR_WORK/clippy.json" "clippy" >"$TMPDIR_WORK/clippy.diag"
    if [ -s "$TMPDIR_WORK/clippy.diag" ]; then
      cat "$TMPDIR_WORK/clippy.diag" >> "$DIAG_FILE"
    else
      cat "$TMPDIR_WORK/clippy.err" >&2
    fi
    summary "clippy" "failed"
  fi
fi

# test
if [ "$FAST" -eq 1 ]; then
  if cargo test -p "$PKG" --locked --message-format=json >"$TMPDIR_WORK/test.json" 2>"$TMPDIR_WORK/test.err"; then
    parse_json "$TMPDIR_WORK/test.json" "test" >"$TMPDIR_WORK/test.diag"
    cat "$TMPDIR_WORK/test.diag" >> "$DIAG_FILE"
    summary "test" "passed"
  else
    parse_json "$TMPDIR_WORK/test.json" "test" >"$TMPDIR_WORK/test.diag"
    if [ -s "$TMPDIR_WORK/test.diag" ]; then
      cat "$TMPDIR_WORK/test.diag" >> "$DIAG_FILE"
    else
      cat "$TMPDIR_WORK/test.err" >&2
    fi
    summary "test" "failed"
  fi
else
  if ! cargo build -p aid-mvvm-bindings-spike --lib --locked >"$TMPDIR_WORK/spike-build.log" 2>&1; then
    cat "$TMPDIR_WORK/spike-build.log"
    summary "test" "failed"
  elif cargo test --locked --message-format=json >"$TMPDIR_WORK/test.json" 2>"$TMPDIR_WORK/test.err"; then
    parse_json "$TMPDIR_WORK/test.json" "test" >"$TMPDIR_WORK/test.diag"
    cat "$TMPDIR_WORK/test.diag" >> "$DIAG_FILE"
    summary "test" "passed"
  else
    parse_json "$TMPDIR_WORK/test.json" "test" >"$TMPDIR_WORK/test.diag"
    if [ -s "$TMPDIR_WORK/test.diag" ]; then
      cat "$TMPDIR_WORK/test.diag" >> "$DIAG_FILE"
    else
      cat "$TMPDIR_WORK/test.err" >&2
    fi
    summary "test" "failed"
  fi
fi

# wasm check
if [ "$FAST" -eq 1 ]; then
  if cargo check -p "$PKG" --locked --target wasm32-unknown-unknown --message-format=json >"$TMPDIR_WORK/wasm.json" 2>"$TMPDIR_WORK/wasm.err"; then
    parse_json "$TMPDIR_WORK/wasm.json" "rustc" >"$TMPDIR_WORK/wasm.diag"
    cat "$TMPDIR_WORK/wasm.diag" >> "$DIAG_FILE"
    summary "wasm-check" "passed"
  else
    parse_json "$TMPDIR_WORK/wasm.json" "rustc" >"$TMPDIR_WORK/wasm.diag"
    if [ -s "$TMPDIR_WORK/wasm.diag" ]; then
      cat "$TMPDIR_WORK/wasm.diag" >> "$DIAG_FILE"
    else
      cat "$TMPDIR_WORK/wasm.err" >&2
    fi
    summary "wasm-check" "failed"
  fi
else
  if cargo check --workspace --locked --target wasm32-unknown-unknown --message-format=json >"$TMPDIR_WORK/wasm.json" 2>"$TMPDIR_WORK/wasm.err"; then
    parse_json "$TMPDIR_WORK/wasm.json" "rustc" >"$TMPDIR_WORK/wasm.diag"
    cat "$TMPDIR_WORK/wasm.diag" >> "$DIAG_FILE"
    summary "wasm-check" "passed"
  else
    parse_json "$TMPDIR_WORK/wasm.json" "rustc" >"$TMPDIR_WORK/wasm.diag"
    if [ -s "$TMPDIR_WORK/wasm.diag" ]; then
      cat "$TMPDIR_WORK/wasm.diag" >> "$DIAG_FILE"
    else
      cat "$TMPDIR_WORK/wasm.err" >&2
    fi
    summary "wasm-check" "failed"
  fi
fi

# aid-mvvm-core binding feature matrix (full mode only).
if [ "$FAST" -eq 0 ]; then
  # core-default-deps: default build must have no binding dependencies.
  if cargo tree -p aid-mvvm-core --locked >"$TMPDIR_WORK/core-default-deps-native.log" 2>"$TMPDIR_WORK/core-default-deps-native.err" \
    && cargo tree -p aid-mvvm-core --locked --target wasm32-unknown-unknown >"$TMPDIR_WORK/core-default-deps-wasm.log" 2>"$TMPDIR_WORK/core-default-deps-wasm.err" \
    && ! grep -qE 'uniffi|tsify|wasm-bindgen' "$TMPDIR_WORK/core-default-deps-native.log" \
    && ! grep -qE 'uniffi|tsify|wasm-bindgen' "$TMPDIR_WORK/core-default-deps-wasm.log"; then
    summary "core-default-deps" "passed"
  else
    cat "$TMPDIR_WORK/core-default-deps-native.log" "$TMPDIR_WORK/core-default-deps-native.err" "$TMPDIR_WORK/core-default-deps-wasm.log" "$TMPDIR_WORK/core-default-deps-wasm.err" >&2 || true
    summary "core-default-deps" "failed"
  fi

  # core-default-native
  if cargo clippy -p aid-mvvm-core --all-targets --locked --message-format=json -- -D warnings >"$TMPDIR_WORK/core-default-native-clippy.json" 2>"$TMPDIR_WORK/core-default-native-clippy.err"; then
    parse_json "$TMPDIR_WORK/core-default-native-clippy.json" "clippy" >"$TMPDIR_WORK/core-default-native-clippy.diag"
    cat "$TMPDIR_WORK/core-default-native-clippy.diag" >> "$DIAG_FILE"
    CORE_DEFAULT_NATIVE_CLIPPY=0
  else
    parse_json "$TMPDIR_WORK/core-default-native-clippy.json" "clippy" >"$TMPDIR_WORK/core-default-native-clippy.diag"
    if [ -s "$TMPDIR_WORK/core-default-native-clippy.diag" ]; then
      cat "$TMPDIR_WORK/core-default-native-clippy.diag" >> "$DIAG_FILE"
    else
      cat "$TMPDIR_WORK/core-default-native-clippy.err" >&2
    fi
    CORE_DEFAULT_NATIVE_CLIPPY=1
  fi
  if cargo test -p aid-mvvm-core --locked --message-format=json >"$TMPDIR_WORK/core-default-native-test.json" 2>"$TMPDIR_WORK/core-default-native-test.err"; then
    parse_json "$TMPDIR_WORK/core-default-native-test.json" "test" >"$TMPDIR_WORK/core-default-native-test.diag"
    cat "$TMPDIR_WORK/core-default-native-test.diag" >> "$DIAG_FILE"
    CORE_DEFAULT_NATIVE_TEST=0
  else
    parse_json "$TMPDIR_WORK/core-default-native-test.json" "test" >"$TMPDIR_WORK/core-default-native-test.diag"
    if [ -s "$TMPDIR_WORK/core-default-native-test.diag" ]; then
      cat "$TMPDIR_WORK/core-default-native-test.diag" >> "$DIAG_FILE"
    else
      cat "$TMPDIR_WORK/core-default-native-test.err" >&2
    fi
    CORE_DEFAULT_NATIVE_TEST=1
  fi
  if [ "$CORE_DEFAULT_NATIVE_CLIPPY" -eq 0 ] && [ "$CORE_DEFAULT_NATIVE_TEST" -eq 0 ]; then
    summary "core-default-native" "passed"
  else
    summary "core-default-native" "failed"
  fi

  # core-default-wasm
  if cargo clippy -p aid-mvvm-core --lib --locked --target wasm32-unknown-unknown --message-format=json -- -D warnings >"$TMPDIR_WORK/core-default-wasm.json" 2>"$TMPDIR_WORK/core-default-wasm.err"; then
    parse_json "$TMPDIR_WORK/core-default-wasm.json" "rustc" >"$TMPDIR_WORK/core-default-wasm.diag"
    cat "$TMPDIR_WORK/core-default-wasm.diag" >> "$DIAG_FILE"
    summary "core-default-wasm" "passed"
  else
    parse_json "$TMPDIR_WORK/core-default-wasm.json" "rustc" >"$TMPDIR_WORK/core-default-wasm.diag"
    if [ -s "$TMPDIR_WORK/core-default-wasm.diag" ]; then
      cat "$TMPDIR_WORK/core-default-wasm.diag" >> "$DIAG_FILE"
    else
      cat "$TMPDIR_WORK/core-default-wasm.err" >&2
    fi
    summary "core-default-wasm" "failed"
  fi

  # core-uniffi-native
  if cargo clippy -p aid-mvvm-core --all-targets --features uniffi --locked --message-format=json -- -D warnings >"$TMPDIR_WORK/core-uniffi-native-clippy.json" 2>"$TMPDIR_WORK/core-uniffi-native-clippy.err"; then
    parse_json "$TMPDIR_WORK/core-uniffi-native-clippy.json" "clippy" >"$TMPDIR_WORK/core-uniffi-native-clippy.diag"
    cat "$TMPDIR_WORK/core-uniffi-native-clippy.diag" >> "$DIAG_FILE"
    CORE_UNIFFI_NATIVE_CLIPPY=0
  else
    parse_json "$TMPDIR_WORK/core-uniffi-native-clippy.json" "clippy" >"$TMPDIR_WORK/core-uniffi-native-clippy.diag"
    if [ -s "$TMPDIR_WORK/core-uniffi-native-clippy.diag" ]; then
      cat "$TMPDIR_WORK/core-uniffi-native-clippy.diag" >> "$DIAG_FILE"
    else
      cat "$TMPDIR_WORK/core-uniffi-native-clippy.err" >&2
    fi
    CORE_UNIFFI_NATIVE_CLIPPY=1
  fi
  if cargo test -p aid-mvvm-core --features uniffi --locked --message-format=json >"$TMPDIR_WORK/core-uniffi-native-test.json" 2>"$TMPDIR_WORK/core-uniffi-native-test.err"; then
    parse_json "$TMPDIR_WORK/core-uniffi-native-test.json" "test" >"$TMPDIR_WORK/core-uniffi-native-test.diag"
    cat "$TMPDIR_WORK/core-uniffi-native-test.diag" >> "$DIAG_FILE"
    CORE_UNIFFI_NATIVE_TEST=0
  else
    parse_json "$TMPDIR_WORK/core-uniffi-native-test.json" "test" >"$TMPDIR_WORK/core-uniffi-native-test.diag"
    if [ -s "$TMPDIR_WORK/core-uniffi-native-test.diag" ]; then
      cat "$TMPDIR_WORK/core-uniffi-native-test.diag" >> "$DIAG_FILE"
    else
      cat "$TMPDIR_WORK/core-uniffi-native-test.err" >&2
    fi
    CORE_UNIFFI_NATIVE_TEST=1
  fi
  if [ "$CORE_UNIFFI_NATIVE_CLIPPY" -eq 0 ] && [ "$CORE_UNIFFI_NATIVE_TEST" -eq 0 ]; then
    summary "core-uniffi-native" "passed"
  else
    summary "core-uniffi-native" "failed"
  fi

  # core-wasm-feature
  if cargo clippy -p aid-mvvm-core --lib --features wasm --locked --target wasm32-unknown-unknown --message-format=json -- -D warnings >"$TMPDIR_WORK/core-wasm-feature.json" 2>"$TMPDIR_WORK/core-wasm-feature.err"; then
    parse_json "$TMPDIR_WORK/core-wasm-feature.json" "rustc" >"$TMPDIR_WORK/core-wasm-feature.diag"
    cat "$TMPDIR_WORK/core-wasm-feature.diag" >> "$DIAG_FILE"
    summary "core-wasm-feature" "passed"
  else
    parse_json "$TMPDIR_WORK/core-wasm-feature.json" "rustc" >"$TMPDIR_WORK/core-wasm-feature.diag"
    if [ -s "$TMPDIR_WORK/core-wasm-feature.diag" ]; then
      cat "$TMPDIR_WORK/core-wasm-feature.diag" >> "$DIAG_FILE"
    else
      cat "$TMPDIR_WORK/core-wasm-feature.err" >&2
    fi
    summary "core-wasm-feature" "failed"
  fi
fi

# Extension point: scripts/verify.d/
VERIFY_D="scripts/verify.d"
if [ -d "$VERIFY_D" ]; then
  shopt -s nullglob
  scripts=()
  for candidate in "$VERIFY_D"/*; do
    if [ -x "$candidate" ] && [ -f "$candidate" ]; then
      scripts+=("$candidate")
    fi
  done
  shopt -u nullglob
  if [ "${#scripts[@]}" -eq 0 ]; then
    summary "verify.d" "skipped"
  else
    for script in "${scripts[@]}"; do
      name="$(basename "$script")"
      if "$script" >"$TMPDIR_WORK/verify-d.log" 2>&1; then
        summary "verify.d/$name" "passed"
      else
        cat "$TMPDIR_WORK/verify-d.log"
        summary "verify.d/$name" "failed"
      fi
    done
  fi
else
  summary "verify.d" "skipped"
fi

# Print combined diagnostics once, after all checks including verify.d/.
# Deduplicate across the whole run (ignoring the tool field, keeping the
# first occurrence) and sort with the existing priority order.
if [ -s "$DIAG_FILE" ]; then
  if ! python3 - "$DIAG_FILE" <<'PY'
import json
import sys

def priority(diag):
    code = diag.get("code") or ""
    if code.startswith("clippy::"):
        return 4
    if diag.get("level") == "error" and diag.get("target_kind") == "test-failure":
        return 3
    if diag.get("level") == "warning":
        return 5
    kind = diag.get("target_kind") or ""
    if kind == "lib":
        return 0
    if kind == "bin":
        return 1
    if kind == "test":
        return 2
    return 3

diagnostics = []
seen = set()
with open(sys.argv[1], encoding="utf-8", errors="replace") as handle:
    for line in handle:
        line = line.strip()
        if not line:
            continue
        diag = json.loads(line)
        key = json.dumps({k: v for k, v in diag.items() if k != "tool"}, sort_keys=True)
        if key not in seen:
            seen.add(key)
            diagnostics.append(diag)

diagnostics.sort(key=priority)
for diag in diagnostics:
    print(json.dumps(diag))
PY
  then
    OVERALL=1
  fi
fi

exit "$OVERALL"
