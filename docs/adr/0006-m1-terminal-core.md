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
| Renderer fallback | **WebGL → DOM** (no canvas addon). Setting `rendering.renderer` can force `webgl` or `dom`. **WebGL context loss / no WebGL2 falls back to DOM** (with limited WebGL retries). Unicode width via **`@xterm/addon-unicode11`** (graphemes addon deferred; optional experimental later). |
| Keybindings settings | T23: **array** of `{ keys, command, args? }` (Windows Terminal style), documented in `spec/settings-1.schema.json`. |
| `session_spawn` | Response includes **`cwd`** (resolved starting cwd) so UI/QA pane names can use it. |
| Ligatures | **Off by default.** When enabled, that pane uses the **DOM** renderer (no `@xterm/addon-ligatures` in the WebGL path). |
| IPC | Tauri 2 **binary `Channel`** for PTY output; commands for write/resize/spawn/kill; credit-based backpressure. No loopback HTTP/WebSocket. |
| PTY | `portable-pty` **0.9.x** via `crates/rx-pty`. Windows: bundled ConPTY NuGet sideload + system fallback; Unix: openpty. |
| Minimum Windows | **Windows 10 1809** (build **17763**). Primary target Windows 11. Refuse sessions on older builds. |
| ConPTY binary | Pin **`Microsoft.Windows.Console.ConPTY` `1.25.261218001`** (MIT). Build verifies SHA-256 (`third_party/conpty/manifest.json`); place `conpty.dll` + `OpenConsole.exe` next to the exe for `portable-pty` sideload; log bundled vs system. |
| ConPTY shutdown | Drain output until EOF; close pseudoconsole on a **non-reader** thread (avoid `ClosePseudoConsole` deadlock). |
| Settings | **JSONC** (`settings.json`) + JSON Schema (`spec/settings-1.schema.json`). Hot reload via directory watch. **UI saves preserve comments/formatting** via `jsonc-parser` `modify`/`applyEdits`. |
| Keybindings | Windows Terminal style: **Ctrl+Shift+T/W** (etc.). Plain **Ctrl+W / Ctrl+T reach the shell**. macOS: **Cmd** replaces Ctrl+Shift for app shortcuts; plain **Ctrl** passes to the shell (except explicit Ctrl+… app chords such as resize). |
| Search | **Ctrl+Shift+F** / **Cmd+F**; Enter next, Shift+Enter prev, Esc close. |
| Themes | **dark** / **light** / **follow-OS**; default **follow-OS** (`appearance.theme: "system"`). |
| Shell exit | `terminal.exitBehavior`: **`keepOpen`** (default) \| **`closeOnSuccess`** \| **`close`**. KeepOpen shows exit banner + restart hint. |
| Splits | **Alt+Shift+=/-** (macOS **Cmd+D** / **Cmd+Shift+D**). Focus: **Ctrl+Alt+Arrow** (Win/Linux; plain **Alt+Arrow** → PTY), **Cmd+Option+Arrow** (macOS). Resize: **Ctrl+Shift+Alt+Arrow** / **Cmd+Ctrl+Arrow**. |
| Tabs | Closing the **last tab closes the window**. |
| Pane names | `"<shell> · <cwd basename>"` (home `~`); duplicates `(2)`… **per window**; WSL shell label = **distro name**; rename sticks; M1 starting cwd only. |
| Test hooks | `window.__RXTERM_TEST__` + `data-testid`s in DEV/test only; stripped from release (CI assert). `getActiveRenderer`: **`webgl` \| `dom`** only. |
| Session restore | **Not in M1** — deferred to **M2**. |
| Layout | Keep the **M0** tree; map logical M1 modules onto `apps/desktop/` and `crates/*` (see spec §2.2). |
| Animation | CSS-only (`opacity` / `transform`); GSAP / Anime.js / Barba.js / Motion banned (ADR 0002). |
| Repo name | Prefer **RXTerm**; do not hardcode the former GitHub name in new code or docs. |

## Consequences

- Frontend `apps/desktop/package.json` declares the pinned `@xterm/*` packages and `jsonc-parser`.
- `crates/rx-pty` depends on `portable-pty` 0.9; trait and I/O land in subsequent M1 tasks.
- Settings parsers strip JSONC comments on read; UI writes use path edits that keep comments.
- Windows CI fetches and SHA-verifies the pinned ConPTY NuGet before the Tauri build.
- CI continues to build and test on windows-latest, ubuntu-latest and macos-latest.

## Coordination: VT API (do not conflict)

Another engineer owns **`crates/rx-vt-api`**: the `VtView` trait (`feed` / `resize`, `line_at_mark`, `cursor_line`, `clean_text`, `scrollback_depth`, generation counter, etc.) and a `StubVt`, plus separate `rx-history` schema PRs into `v2`.

M1 agents must **not** introduce a competing VT abstraction or crate name. The M0 stub `crates/rx-vt` stays untouched for headless behaviour; M2 implements `VtView` on the real headless model. If those PRs land on `v2` first, rebase this M1 stack onto updated `v2`.
