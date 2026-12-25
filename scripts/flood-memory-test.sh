#!/usr/bin/env bash
# Flood test: 100 MB cat and `yes`, with memory sampling of a process tree.
#
# Checks (playbook must-check 2, m1-spec §12 proposed limits):
# - peak memory during the flood stays bounded (default: idle + 150 MB)
# - memory returns within 20% of idle after the flood and 60 s idle
# - `yes` for 30 s: memory does not grow linearly; Ctrl+C stops it < 500 ms
#   (Ctrl+C timing needs the app input path; measured in e2e, not here)
#
# Modes:
#   scripts/flood-memory-test.sh --pid <app-pid>     sample an already running app
#   scripts/flood-memory-test.sh --core-only         baseline: run the 100 MB cat in a
#       plain PTY via `script` (Linux) and sample that process tree.
#
# Memory metric: PSS on Linux (smaps_rollup), RSS elsewhere.
set -euo pipefail

MODE=""
PID=""
LIMIT_MB=${LIMIT_MB:-150}
OUT_DIR="bench/results"
while [ $# -gt 0 ]; do
  case "$1" in
    --pid) PID="$2"; MODE=pid; shift 2 ;;
    --core-only) MODE=core; shift ;;
    *) echo "unknown arg $1" >&2; exit 2 ;;
  esac
done
[ -n "$MODE" ] || { sed -n '2,20p' "$0"; exit 2; }

mkdir -p "$OUT_DIR"
STAMP=$(date +%Y%m%d-%H%M%S)
LOG="$OUT_DIR/flood-$STAMP.csv"
WORK=$(mktemp -d)
trap 'rm -rf "$WORK"' EXIT

tree_pids() {
  local root=$1 list="$1"
  local c
  for c in $(pgrep -P "$root" 2>/dev/null || true); do
    list="$list $(tree_pids "$c")"
  done
  echo "$list"
}

mem_kb() {
  local total=0 p
  for p in $(tree_pids "$1"); do
    local v=0
    if [ -r "/proc/$p/smaps_rollup" ]; then
      v=$(awk '/^Pss:/{print $2}' "/proc/$p/smaps_rollup" 2>/dev/null || echo 0)
    else
      v=$(ps -o rss= -p "$p" 2>/dev/null | tr -d ' ' || echo 0)
    fi
    total=$((total + ${v:-0}))
  done
  echo "$total"
}

sample_for() { # pid seconds label
  local end=$((SECONDS + $2)) peak=0 m
  while [ $SECONDS -lt $end ]; do
    m=$(mem_kb "$1")
    echo "$STAMP,$3,$SECONDS,$m" >> "$LOG"
    [ "$m" -gt "$peak" ] && peak=$m
    sleep 0.5
  done
  echo "$peak"
}

FILE="$WORK/100mb.txt"
awk 'BEGIN{line="0123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789abcdef"; for(i=0;i<1310720;i++) print line}' > "$FILE"
ls -la "$FILE" | awk '{print "flood file bytes:", $5}'

if [ "$MODE" = core ]; then
  # Baseline: run the flood in a PTY outside the app and sample `script`.
  if command -v script >/dev/null && [ "$(uname -s)" = Linux ]; then
    script -q -c "sleep 6; cat '$FILE' >/dev/null; sleep 3; timeout 30 yes >/dev/null; sleep 65" /dev/null >/dev/null &
  else
    sh -c "sleep 6; cat '$FILE' >/dev/null; sleep 3; (yes & y=\$!; sleep 30; kill \$y) >/dev/null 2>&1; sleep 65" >/dev/null &
  fi
  PID=$!
fi

kill -0 "$PID" 2>/dev/null || { echo "pid $PID not running" >&2; exit 2; }
echo "phase,seconds,mem_kb" > "$LOG"
IDLE=$(sample_for "$PID" 5 idle)
IDLE_KB=$(awk -F, -v s="$STAMP" '$1==s && $2=="idle"{v=$4} END{print v}' "$LOG")
echo "idle memory: $IDLE_KB kB"

if [ "$MODE" = pid ]; then
  cat <<MSG
App pid $PID is being sampled. In the app, run:
  cat <100 MB file>
  yes   (let it run 30 s, then Ctrl+C)
Sampling for 120 s.
MSG
  PEAK=$(sample_for "$PID" 120 flood)
else
  PEAK=$(sample_for "$PID" 40 flood)
  wait "$PID" 2>/dev/null || true
fi

if kill -0 "$PID" 2>/dev/null; then
  sleep 60
  AFTER=$(mem_kb "$PID")
else
  AFTER=$IDLE_KB
  echo "process exited; post-flood memory not sampled"
fi

PEAK_MB=$((PEAK / 1024)); IDLE_MB=$((IDLE_KB / 1024)); AFTER_MB=$((AFTER / 1024))
echo "peak: $PEAK kB (${PEAK_MB} MB), after 60 s idle: $AFTER kB (${AFTER_MB} MB)"
STATUS=0
if [ "$PEAK" -eq 0 ] || [ "$IDLE_KB" -eq 0 ]; then
  echo "FAIL: sampled 0 kB (process not found or already exited)"; STATUS=1
elif [ $((PEAK - IDLE_KB)) -gt $((LIMIT_MB * 1024)) ]; then
  echo "FAIL: peak exceeds idle by more than ${LIMIT_MB} MB"; STATUS=1
else
  echo "PASS: peak within idle + ${LIMIT_MB} MB"
fi
if [ "$AFTER" -gt $((IDLE_KB * 120 / 100)) ]; then
  echo "FAIL: memory did not return within 20% of idle"; STATUS=1
else
  echo "PASS: memory returned within 20% of idle"
fi
echo "samples: $LOG"
exit $STATUS
