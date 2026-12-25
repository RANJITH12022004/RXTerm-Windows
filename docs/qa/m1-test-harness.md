# M1 back-end test harness (QA scaffolding)

Branch: `qa/m1-harness` (local). Base: `v2` @ `77ed57a`.

## What runs today

| Target | Command | Notes |
|---|---|---|
| VT fixtures vs reference model | `cargo test -p rx-vt --test vt_fixtures` | 30 seeded cases; chunk-invariance per fixture |
| VT chunk-split property tests | `cargo test -p rx-vt --test vt_chunk_proptest` | proptest, 256 cases each |
| .rxrec integrity/recovery/replay | `cargo test -p rx-record --test rxrec_integrity` | **`#[ignore = "M3"]`** — recording is M3; M1 only builds the PTY output tap |
| RXS goldens + schema + asciicast v3 shape | `cargo test -p rx-export --test rxs_roundtrip` | schema check needs `npm ci` in apps/desktop |
| VT throughput bench | `cargo bench -p rx-vt --bench vt_throughput` | reference model |
| OSC scan bench | `cargo bench -p rx-shellint --bench osc_scan` | reference scanner |
| .rxrec codec bench | `cargo bench -p rx-record --bench rxrec_codec` | reference codec |
| Cold start (hyperfine) | `scripts/bench-cold-start.sh target/release/rxterm-desktop` | launch + hold; see script header |
| Flood + memory | `scripts/flood-memory-test.sh --pid <pid>` or `--core-only` | PSS sampling on Linux |

## What is pending (ignored or feature-gated)

| Area | Gate | Enable when |
|---|---|---|
| rx-pty real-shell integration | `crates/rx-pty/tests/pty_integration.rs`, feature `qa-pty-api` | rx-pty T02-T04 API lands |
| PTY echo latency bench | `crates/rx-pty/benches/pty_echo_latency.rs`, feature `qa-pty-api` | same |
| Product VT fixture comparison | feature `qa-vt-product` on rx-vt | headless VT (M2) |
| Product .rxrec reader | `#[ignore = "M3"]`, feature `qa-rxrec-api` | rx-record (M3) |
| `@xterm/headless` cross-check | `npm run vt:xterm-crosscheck` (apps/desktop) | Separate CI job; Rust goldens remain SoT |
| Product export round trip | ignored placeholder, feature `qa-export-api` | rx-export (M4) |

Run pending PTY tests:

```bash
cargo test -p rx-pty --features qa-pty-api --test pty_integration
cargo bench -p rx-pty --features qa-pty-api --bench pty_echo_latency
```

## API contract the implementation must match (rx-pty)

Taken from the T02-T04 branches (`cursor/m1-t04-io-shutdown-df19` @ `63f3804`) and m1-spec §3. The harness was compiled and run against that branch on Linux: 12/12 integration tests passed.

- `rx_pty::spawn(SpawnRequest) -> Result<SpawnedSession, PtyError>`; `SpawnedSession { session: NativePtySession, cwd }`
- `SpawnRequest::new(program, session_id)`, `.args(..)`, `.cwd(..)`, `.size(TermSize)`
- `trait PtySession { write(&[u8]); resize(TermSize); kill(); child_pid() -> Option<u32>; state() -> SessionState; size() -> TermSize; }`
- `NativePtySession::output_rx() -> &Receiver<OutputEvent>`; `OutputEvent::Data(OutputChunk { bytes, .. })`, `OutputEvent::Exit(SessionExit { exit_code: u32, signal: Option<String>, success })`; exit is delivered after the last data.
- `NativePtySession::shutdown(Duration)`; `Drop` shuts down a running session.
- `TermSize::new(cols, rows)`; resize and spawn clamp to `MIN_COLS = 2`, `MIN_ROWS = 1`.
- `PtyError::SpawnFailed { program, message }` for a missing absolute executable.

Windows expectations not yet exercised (no Windows run): cmd marker uses `echo RXMARK^_<tag>`; size query uses PowerShell `$Host.UI.RawUI.WindowSize`, so cmd is skipped for the resize check.

## Other contracts

- VT: a product model must provide `feed(&[u8])`, `resize(cols, rows)` and a snapshot convertible to the golden format in `fixtures/vt/README.md`.
- .rxrec: see layout assumptions in `fixtures/rxrec/README.md`.
- RXS: exports must validate against `spec/rxs-1.schema.json`; asciicast must be v3.

## Latency budgets

Release gate: p95 keystroke-to-paint < 30 ms. Stretch goal: < 16 ms, tracked and reported, non-blocking (Roxxie ruling).
