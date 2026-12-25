#!/usr/bin/env bash
# Assert negative fixtures FAIL and the positive fixture PASSES (static checks only).
set -euo pipefail
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PY="${PYTHON:-}"
if [ -z "$PY" ]; then
  if command -v python3 >/dev/null 2>&1; then PY=python3
  elif command -v python >/dev/null 2>&1; then PY=python
  elif command -v py >/dev/null 2>&1; then PY=py
  else echo "error: Python 3 not found" >&2; exit 2
  fi
fi
CHECK="$HERE/check_security_baseline.py"
FIX="$HERE/fixtures"

fail_fixtures=(
  fail-websecurity
  fail-null-csp
  fail-tcp-8765
  fail-loose-csp
  fail-capabilities
  fail-eval
  fail-tauri-flags
)

echo "=== security-baseline fixture tests ==="
failures=0

for name in "${fail_fixtures[@]}"; do
  echo "-- expect FAIL: $name"
  set +e
  "$PY" "$CHECK" --repo "$FIX/$name" --skip-tools >/tmp/sb-"$name".out 2>&1
  code=$?
  set -e
  if [ "$code" -ne 1 ]; then
    echo "ERROR: $name expected exit 1, got $code"
    cat /tmp/sb-"$name".out
    failures=$((failures + 1))
  else
    echo "OK: $name failed as expected"
  fi
done

echo "-- expect PASS: pass-baseline"
set +e
"$PY" "$CHECK" --repo "$FIX/pass-baseline" --skip-tools >/tmp/sb-pass-baseline.out 2>&1
code=$?
set -e
if [ "$code" -ne 0 ]; then
  echo "ERROR: pass-baseline expected exit 0, got $code"
  cat /tmp/sb-pass-baseline.out
  failures=$((failures + 1))
else
  echo "OK: pass-baseline passed"
fi

if [ "$failures" -ne 0 ]; then
  echo "Fixture tests FAILED ($failures)"
  exit 1
fi
echo "All fixture tests passed"
exit 0
