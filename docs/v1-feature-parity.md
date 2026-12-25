# V1 → V2 feature parity

V2 must eventually support every V1 feature found in the committed UI, README, screenshots, and remaining backend stubs. Sources inspected before removal: `renderer/**`, `electron/**`, `backend/ai_bridge.py`, historical `README.md`, `Screenshots/`, and the former root `package.json`.

The V1 Electron app (including `webSecurity: false` and the unauthenticated localhost WebSocket on port **8765**) was removed from the `v2` branch. Feature inventory below is preserved for tracking. Product work lives under `apps/desktop` and `crates/`.

Animation libraries (GSAP / Anime.js / Barba.js) are **not** carried forward; motion is CSS-only (ADR 0002). Behavioural parity still applies.

| V1 feature | Evidence | V2 milestone | Notes |
|---|---|---|---|
| xterm.js terminal rendering | `Terminal.jsx`, `@xterm/*` | **M1** | WebGL addon + DOM fallback |
| Multi-tab sessions (`Ctrl+T` / `Ctrl+W`) | `TabBar.jsx`, `useShortcuts.js`, README | **M1** | Independent PTY per tab |
| Split panes (vertical / horizontal / clear) | `Ctrl+Shift+E/D/Q`, `terminalStore` pane APIs, Screenshots | **M1** | Nested splits |
| Custom title bar + window chrome | `TitleBar.jsx` | **M1** | Tauri decorations / custom title bar |
| Themes / “hacker” visual identity | `ThemeSettings.jsx`, `themes/hacker.css`, Screenshots | **M1** | Bundled fonts; no Google Fonts CDN |
| Theme settings UI | `ThemeSettings.jsx`, `Ctrl+Shift+T` | **M1** | Settings panel |
| Copy / paste & selection | Terminal / Electron shell | **M1** | Multi-line paste warning |
| Terminal search | `@xterm/addon-search` | **M1** | |
| Clickable links | `@xterm/addon-web-links` | **M1** | Validated OS open |
| Boot / splash screen | `BootScreen.jsx`, Screenshots “Boot Screen” | **M7** (polish) | Optional; lighter than V1 boot theatre |
| File explorer + path injection | `FileExplorer.jsx`, Screenshots, README | **M6** | Click-to-`cd`, inject path at cursor |
| Fuzzy search in explorer (`Ctrl+P`) | `useShortcuts.js`, README | **M6** | When explorer open |
| Drag-and-drop path / file drop | `DropzoneOverlay.jsx`, `useDragDrop.js` | **M6** | |
| Live system dashboard (CPU/RAM/disk/net, processes) | `SystemPanel.jsx`, `useMetrics.js`, Screenshots | **M6** | Lighter panel than V1 charts |
| Toggle metrics (`Ctrl+Shift+M`) | `useShortcuts.js`, README | **M6** | |
| Natural language → command (NL bar, `Ctrl+Space`) | `NLBar.jsx`, `ai_bridge.py`, README | **M6** | Optional AI; insert for review, never auto-run |
| AI autocomplete / suggestions from history | `terminalStore` autocomplete + ghost text, `Terminal.jsx` | **M5** (local) + **M6** (AI) | Local ranker first; AI optional |
| Error Whisperer (fix on failure) | `ErrorPanel.jsx`, README | **M6** | Grounded in recorded command block |
| Explain command (AI) | `ai_bridge.py` / NL flows | **M6** | |
| Command history timeline + rerun | `HistoryTimeline.jsx`, Screenshots, README | **M2** (log) + **M5**/`M6` (UX) | Exit code/duration from shell integration |
| History view toggle (`Ctrl+Shift+H`) | `useShortcuts.js` | **M2** / **M6** | |
| Snippet library (CRUD, fuzzy, import/export) | `SnippetLibrary.jsx`, Screenshots, README | **M6** | |
| Open snippets (`Ctrl+Shift+S`) | `useShortcuts.js` | **M6** | |
| Session recording toggle (`Ctrl+Shift+R`) | `TitleBar.jsx`, shortcuts, README | **M3** | Flight recorder off by default (ADR 0003); manual REC |
| Session replay (speed, scrub) | `ReplayView.jsx`, Screenshots garbled-replay lesson | **M3** | Deterministic + keyframes; fix V1 resize bugs |
| `.nexrec` proprietary recordings | README, plan §2 | **M8** (import best-effort) | V2 recording storage is binary checksummed **`.rxrec`** (not JSONL); RXS remains the public export |
| SQLite command / snippet / session store | README architecture, committed `rxterm.db` (removed) | **M2**–**M5** | Fresh schema; no keystroke logging |
| Gemini / cloud AI provider | `ai_bridge.py`, `package.json` context | **M6** | BYOK + local providers; off until configured |
| Electron installer (NSIS) | `package.json` build.win | **M8** | Replaced by Tauri NSIS/MSI; see `docs/releases.md` |
| Windows-only PTY (pywinpty) | backend / README | **M1** (Win) / **M9** (Linux/macOS polish) | CI builds all three from M0 |
| SSH session management (planned in V1 README) | README “Planned features” | **M9** | Not shipped in V1 UI |
| Theme marketplace (planned) | README | Later / post-M9 | Out of V1 shipped scope |
| Plugin API (planned) | README | **M9** groundwork | |

## Explicit non-goals from V1

- GSAP / Anime.js / Barba.js view transitions and timelines → CSS-only motion
- Unauthenticated localhost WebSocket API → Tauri IPC only
- `webSecurity: false` / unrestricted permissions → strict CSP and capabilities
- Committed personal databases and build leftovers → gitignored
- Root `npm start` / Electron scripts → Tauri only (`apps/desktop`)

## Tracking rule

A V1 row is “done” when the V2 milestone acceptance criteria covering that behaviour pass. New V1 discoveries should be appended here with evidence paths.
