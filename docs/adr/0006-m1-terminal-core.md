# ADR 0006: M1 terminal core decisions

- **Status:** Accepted
- **Date:** 2026-12-25
- **Deciders:** Ranjith Kumar Dasari (PM decisions via Roxxie)
- **Spec:** [docs/specs/m1-spec.md](../specs/m1-spec.md)

## Context

M1 delivers PTY sessions, xterm.js rendering, tabs/splits, profiles, clipboard, search, links, settings, themes and bundled fonts. Several product and technical choices were open in the draft spec.

## Decision

| Topic | Choice |
|---|---|
| xterm.js | Pin **`@xterm/xterm` 5.5.x** (same major as V1 and M0). Scoped addons match that line. Do not move to 6.x until addon peer ranges and `@xterm/headless` alignment are verified in a later ADR. |
| Renderer fallback | **WebGL → canvas → DOM**. Setting `rendering.renderer` can force one. Context-loss falls back with limited WebGL retries. |
| Ligatures | **Off by default.** When enabled, that pane uses the **DOM** renderer (no `@xterm/addon-ligatures` in the WebGL path). |
| IPC | Tauri 2 **binary `Channel`** for PTY output; commands for write/resize/spawn/kill; credit-based backpressure. No loopback HTTP/WebSocket. |
| PTY | `portable-pty` **0.9.x** via `crates/rx-pty`. System ConPTY on Windows; openpty on Unix. |
| Minimum Windows | **Windows 10 1809** (build **17763**). Primary target Windows 11. Refuse sessions on older builds. |
| ConPTY shutdown | Drain output until EOF; close pseudoconsole on a **non-reader** thread (avoid `ClosePseudoConsole` deadlock). |
| Settings | **JSONC** (`settings.json`) + JSON Schema (`spec/settings-1.schema.json`). Hot reload via directory watch. |
| Keybindings | Windows Terminal style: **Ctrl+Shift+T/W** (etc.). Plain **Ctrl+W / Ctrl+T reach the shell**. macOS: **Cmd+T / Cmd+W**. |
| Session restore | **Not in M1** — deferred to **M2**. |
| Layout | Keep the **M0** tree; map logical M1 modules onto `apps/desktop/` and `crates/*` (see spec §2.2). |
| Animation | CSS-only (`opacity` / `transform`); GSAP / Anime.js / Barba.js / Motion banned (ADR 0002). |
| Repo name | Prefer **RXTerm**; do not hardcode the former GitHub name in new code or docs. |

## Consequences

- Frontend `apps/desktop/package.json` declares the pinned `@xterm/*` packages.
- `crates/rx-pty` depends on `portable-pty` 0.9; trait and I/O land in subsequent M1 tasks.
- Settings parsers must strip JSONC comments; the UI may rewrite without preserving comments.
- CI continues to build and test on windows-latest, ubuntu-latest and macos-latest.
