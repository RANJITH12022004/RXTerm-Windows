#!/usr/bin/env bash
# Launch RXTerm; require a ready file from first paint, then a short liveness hold.
# Any early exit (including exit code 0) fails the smoke. Usage:
#   ci-smoke-launch.sh [--xvfb] <binary>
set -euo pipefail

XVFB=0
if [[ "${1:-}" == "--xvfb" ]]; then
  XVFB=1
  shift
fi

BIN="${1:?binary path required}"
# Max time to wait for the ready file (window shown + frontend first paint).
HOLD_SECS="${RXTERM_SMOKE_HOLD_SECS:-8}"
# After ready, require the process to stay alive this many more seconds.
POST_READY_SECS="${RXTERM_SMOKE_POST_READY_SECS:-3}"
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

fail_post_ready() {
  local code="${1:-1}"
  echo "error: process exited with code ${code} during post-ready liveness (${POST_READY_SECS}s)" >&2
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

echo "Smoke: launching $BIN (ready-wait=${HOLD_SECS}s, post-ready=${POST_READY_SECS}s, ready=$READY_FILE)"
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
ready=0
while (( SECONDS < deadline )); do
  if [[ -f "$READY_FILE" ]]; then
    echo "Smoke: ready signal at $READY_FILE"
    ready=1
    break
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

if [[ "$ready" -ne 1 ]]; then
  if kill -0 "$PID" 2>/dev/null; then
    echo "error: no ready signal within ${HOLD_SECS}s (window/paint gate failed)" >&2
    exit 1
  fi
  set +e
  wait "$PID"
  code=$?
  set -e
  fail_early "$code"
fi

# Process must still be alive a few seconds after first paint.
post_deadline=$((SECONDS + POST_READY_SECS))
while (( SECONDS < post_deadline )); do
  if ! kill -0 "$PID" 2>/dev/null; then
    set +e
    wait "$PID"
    code=$?
    set -e
    fail_post_ready "$code"
  fi
  sleep 0.25
done

if kill -0 "$PID" 2>/dev/null; then
  echo "Launch smoke OK (ready + alive ${POST_READY_SECS}s after paint)"
  exit 0
fi

set +e
wait "$PID"
code=$?
set -e
fail_post_ready "$code"
