# RXTerm V2 security-baseline check (committed under scripts/security-baseline/)

Built 25 Dec 2026 (IST).

## Files
| File | Purpose |
|---|---|
| `check_security_baseline.py` | The check. Python 3.8+ standard library only |
| `check_security_baseline.sh` | bash wrapper (Linux/macOS/Git Bash) that finds python3/python/py |
| `security-baseline.allowlist.json` | Scan scope and allowlists (loopback mentions, front-end sinks, capabilities). Every entry has a reason |
| `deny.toml` | Starter cargo-deny config, used only when the repo has no `deny.toml`. Bans axum, warp, tiny_http, actix-web, tungstenite, tokio-tungstenite |
| `ci-job-snippet.yml` | Ready-to-paste GitHub Actions job |
| `runs/` | Clean exports of v2 `77ed57a` and PR #4 `e44f150` (`git archive`) |
| `fixtures/` | Minimal negative fixtures + one positive; each fail-* must exit 1 |
| `run_fixture_tests.sh` | Asserts fail fixtures exit 1 and `pass-baseline` exits 0 |
| `results/` | Saved output of each run |

## Run
```bash
cd scripts/security-baseline
python3 check_security_baseline.py --repo /path/to/RXTerm            # local: missing tools warn
python3 check_security_baseline.py --repo /path/to/RXTerm --strict   # CI: missing tools fail
python3 check_security_baseline.py --repo /path/to/RXTerm --skip-tools
python3 check_security_baseline.py --repo ... --json results.json
```
Exit codes: 0 pass (warnings allowed), 1 one or more FAIL, 2 bad arguments or config.
Strict mode also turns on automatically when `GITHUB_ACTIONS=true` or `RXTERM_SECURITY_STRICT=1`.

## What it checks
1. **Listeners (scan roots `apps/` and `crates/`, explicit in the allowlist):** TcpListener/UdpSocket/UnixListener/TcpSocket, axum/warp/tiny_http/actix-web/hyper::server/HttpServer, tungstenite/WebSocket servers, bind/listen calls, Node `createServer`, named pipes, port 8765, and any mention of 127.0.0.1, 0.0.0.0, localhost, [::1], [::]. Direct dependencies on server crates in Cargo.toml/package.json fail. Lockfile occurrences only warn, because Tauri itself pulls `hyper`/`reqwest` (HTTP client) and `ws`.
   Allowed loopback mentions: `devUrl` localhost in tauri config, `ipc.localhost`/`tauri.localhost` in the CSP, and the Vite dev config.
   If Electron code is copied into `apps/` or `crates/`, it is scanned.
2. **Legacy V1 at repo root** (`electron/`, `renderer/`, `backend/`, root `package.json`): warning only, since it is out of scope and being removed.
3. **Tauri config:** CSP missing/null fails; `unsafe-eval` fails; script sources other than 'self'/'none'/nonce/hash fail; connect-src limited to 'self', ipc: and tauri/ipc localhost schemes; `dangerousDisableAssetCspModification`, `dangerousRemoteDomainIpcAccess`, `withGlobalTauri`, `devtools`; the `devtools` Cargo feature; remote window URLs or frontendDist; asset protocol with empty or `**` scope. `webSecurity: false` or `webSecurity: <variable>` anywhere in the scan roots fails.
4. **Capabilities:** `shell:`, `fs:`, `http:`, `opener:`, `process:`, `clipboard-manager:`, `sql:`, `upload:` permissions and `**`/`*` scopes fail unless listed in `allow.capabilities`; `remote` capabilities fail; webview-creation permissions fail unless allowlisted.
5. **Front end:** eval(, new Function, Function("..."), dangerouslySetInnerHTML, document.write, remote `<script src>`. Allowlist: `allow.frontend_sinks`.
6. **release.yml:** fails if `contents: write` or `write-all` is set at workflow level, or on any job other than `publish`. Warns if signing is not configured. Other workflows without a `permissions:` block get a warning.
7. **Tools:** cargo audit, cargo deny (advisories, bans, sources), npm audit `--omit=dev --audit-level=high` (or pnpm `--prod` if a pnpm lockfile exists) in `apps/desktop`, gitleaks.

## Platform notes
- Written for ubuntu CI runners; tested on Linux.
- Pure Python with pathlib, so it should run on Windows and macOS too, but that was not tested. On Windows use `py check_security_baseline.py --repo .`. npm/pnpm are `.cmd` shims on Windows; `shutil.which` finds them, but if launching fails the step reports an error rather than passing silently.
- The gitleaks `dir` subcommand needs gitleaks 8.19+; older versions fall back to `detect --no-git`.
## Fixture tests
```bash
bash scripts/security-baseline/run_fixture_tests.sh
```
