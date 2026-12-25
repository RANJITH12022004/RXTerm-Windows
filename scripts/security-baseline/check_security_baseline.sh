#!/usr/bin/env bash
# Portable wrapper: runs the Python security-baseline check.
# Works on Linux/macOS (bash) and Git Bash on Windows. On Windows PowerShell run:
#   py scripts/security-baseline/check_security_baseline.py --repo .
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
exec "$PY" "$HERE/check_security_baseline.py" "$@"