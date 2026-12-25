#!/usr/bin/env bash
# Launch RXTerm and require either a ready file or process liveness for HOLD_SECS.
# Any early exit (including exit code 0) fails the smoke. Usage:
#   ci-smoke-launch.sh [--xvfb] <binary>
set -euo pipefail

XVFB=0
if [[ "${1:-}" == "--xvfb" ]]; then
  XVFB=1
  shift
fi

BIN="${1:?binary path required}"
HOLD_SECS="${RXTERM_SMOKE_HOLD_SECS:-8}"
READY_DIR="${TMPDIR:-/tmp}"
READY_FILE="${RXTERM_CI_READY_FILE:-$READY_DIR/rxterm-ready-$$.txt}"
rm -f "$READY_FILE"
export RXTERM_CI_READY_FILE="$READY_FILE"

fail_early() {
  local code="${1:-1}"
  echo "error: process exited early with code ${code} before ready/hold (${HOLD_SECS}s)" >&2
  # Exit code 0 from the app still means smoke failure (never "always pass").
  if [[ "$code" -eq 0 ]]; then
    exit 1
  fi
  exit "$code"
}

if [[ ! -f "$BIN" ]]; then
  echo "error: binary not found: $BIN" >&2
  exit 1
fi
chmod +x "$BIN" 2>/dev/null || true

run_bin() {
  if [[ "$XVFB" -eq 1 ]]; then
    xvfb-run -a "$BIN"
  else
    "$BIN"
  fi
}

echo "Smoke: launching $BIN (hold=${HOLD_SECS}s, ready=$READY_FILE)"
run_bin &
PID=$!
echo "Smoke: pid=$PID"

cleanup() {
  if kill -0 "$PID" 2>/dev/null; then
    kill "$PID" 2>/dev/null || true
    # Give WebView a moment, then force.
    sleep 0.5
    kill -9 "$PID" 2>/dev/null || true
    wait "$PID" 2>/dev/null || true
  fi
  rm -f "$READY_FILE"
}
trap cleanup EXIT

deadline=$((SECONDS + HOLD_SECS))
while (( SECONDS < deadline )); do
  if [[ -f "$READY_FILE" ]]; then
    echo "Launch smoke OK (ready signal at $READY_FILE)"
    exit 0
  fi
  if ! kill -0 "$PID" 2>/dev/null; then
    set +e
    wait "$PID"
    code=$?
    set -e
    fail_early "$code"
  fi
  sleep 0.25
done

if kill -0 "$PID" 2>/dev/null; then
  echo "Launch smoke OK (alive for ${HOLD_SECS}s)"
  exit 0
fi

set +e
wait "$PID"
code=$?
set -e
fail_early "$code"
