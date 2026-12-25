#!/usr/bin/env bash
# Launch RXTerm and require either a ready file or process liveness for HOLD_SECS.
# Fails on early exit / non-zero crash. Usage: ci-smoke-launch.sh [--xvfb] <binary>
set -euo pipefail

XVFB=0
if [[ "${1:-}" == "--xvfb" ]]; then
  XVFB=1
  shift
fi

BIN="${1:?binary path required}"
HOLD_SECS="${RXTERM_SMOKE_HOLD_SECS:-8}"
READY_FILE="${RXTERM_CI_READY_FILE:-$(mktemp -t rxterm-ready.XXXXXX)}"
rm -f "$READY_FILE"
export RXTERM_CI_READY_FILE="$READY_FILE"

if [[ ! -x "$BIN" && ! -f "$BIN" ]]; then
  echo "error: binary not found: $BIN" >&2
  exit 1
fi

run_bin() {
  if [[ "$XVFB" -eq 1 ]]; then
    xvfb-run -a "$BIN"
  else
    "$BIN"
  fi
}

run_bin &
PID=$!

cleanup() {
  if kill -0 "$PID" 2>/dev/null; then
    kill "$PID" 2>/dev/null || true
    wait "$PID" 2>/dev/null || true
  fi
  rm -f "$READY_FILE"
}
trap cleanup EXIT

deadline=$((SECONDS + HOLD_SECS))
ready=0
while (( SECONDS < deadline )); do
  if [[ -f "$READY_FILE" ]]; then
    ready=1
    echo "Launch smoke OK (ready signal at $READY_FILE)"
    exit 0
  fi
  if ! kill -0 "$PID" 2>/dev/null; then
    set +e
    wait "$PID"
    code=$?
    set -e
    echo "error: process exited early with code ${code} before ready/hold (${HOLD_SECS}s)" >&2
    exit "${code:-1}"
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
echo "error: process died at end of hold with code ${code}" >&2
exit "${code:-1}"
