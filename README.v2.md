# RXTerm V2

Clean rewrite on the `v2` branch of **`RANJITH12022004/RXTerm`** (single repo for Windows, Linux, and macOS releases). Stack: **Tauri 2**, Rust workspace, **React + TypeScript + Vite**, **xterm.js**. Licence: MIT.

V1 Electron/Python sources remain in this branch for reference; do not extend them. Product work happens under `apps/desktop` and `crates/`. See `docs/v1-feature-parity.md` and `docs/releases.md`.

## Layout

```
apps/desktop/          Tauri 2 + React UI
crates/rx-pty          PTY wrapper (stub)
crates/rx-vt           Headless VT (stub)
crates/rx-shellint     OSC / shell integration (stub)
crates/rx-record       Flight recorder / recordings (stub)
crates/rx-redact       Redaction (stub)
crates/rx-history      Command history / learning store (stub)
crates/rx-export       RXS / asciicast export (stub)
crates/rx-mcp          Optional local MCP (stub)
docs/adr/              Architecture Decision Records
spec/                  RXS draft + JSON Schema
fixtures/              Golden fixtures (later milestones)
```

## Owner decisions (override plan defaults)

- Flight recorder **off** by default
- Platforms: Windows first, then Linux, then macOS (CI builds all three from M0)
- No GSAP / Anime.js / Barba.js / Motion anywhere in the V2 dependency tree
- Development agents: **Auto mode only**

## Milestone

M0 foundations are in progress on feature branches targeting `v2`. See the merged plan and `docs/adr/`.
