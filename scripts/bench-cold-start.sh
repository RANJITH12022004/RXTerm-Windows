#!/usr/bin/env bash
# Cold-start timing for the RXTerm desktop binary with hyperfine.
#
# Budgets: cold start to first prompt < 800 ms (plan-final §4); playbook < 1 s.
# The M0/M1 shell has no "first prompt" marker yet, so by default this measures
# process start until the app has been up for HOLD seconds and is then stopped.
# That number includes HOLD and is only useful for comparing builds. Once the
# app writes a startup marker (e.g. RXTERM_STARTUP_LOG with "first_prompt_ms"),
# pass --marker to read it instead.
#
# Usage:
#   scripts/bench-cold-start.sh [path/to/rxterm-desktop] [--runs N] [--hold SECONDS]
# Linux needs a display; the script uses xvfb-run when DISPLAY is unset.
set -euo pipefail

BIN="${1:-target/release/rxterm-desktop}"
shift || true
RUNS=10
HOLD=4
while [ $# -gt 0 ]; do
  case "$1" in
    --runs) RUNS="$2"; shift 2 ;;
    --hold) HOLD="$2"; shift 2 ;;
    *) echo "unknown arg $1" >&2; exit 2 ;;
  esac
done

command -v hyperfine >/dev/null || { echo "hyperfine not installed" >&2; exit 2; }
[ -x "$BIN" ] || { echo "binary not found: $BIN (build with: cd apps/desktop && npx tauri build --no-bundle)" >&2; exit 2; }
BIN=$(cd "$(dirname "$BIN")" && pwd)/$(basename "$BIN")

RUNNER=""
if [ "$(uname -s)" = "Linux" ] && [ -z "${DISPLAY:-}" ] && command -v xvfb-run >/dev/null; then
  RUNNER="xvfb-run -a"
fi

TMP=$(mktemp -d)
trap 'rm -rf "$TMP"' EXIT
cat > "$TMP/launch.sh" <<INNER
#!/usr/bin/env bash
"$BIN" >/dev/null 2>&1 &
pid=\$!
sleep $HOLD
kill \$pid 2>/dev/null || true
wait \$pid 2>/dev/null || true
exit 0
INNER
chmod +x "$TMP/launch.sh"

OUT="bench/results/cold-start-$(uname -s)-$(git rev-parse --short HEAD 2>/dev/null || echo nogit).json"
mkdir -p bench/results
echo "Measuring launch + ${HOLD}s hold, $RUNS runs (subtract ${HOLD}s for a rough launch cost)."
$RUNNER hyperfine --warmup 1 --runs "$RUNS" --export-json "$OUT" "$TMP/launch.sh"
echo "Results: $OUT"
