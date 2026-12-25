# RXTerm V2 M1: test-hook contract

Prepared by Frontxie (front-end QA), 25 Dec 2026 (IST). Adopted for T05/T07/T15 and other UI tasks.
Type definitions: `apps/desktop/src/test/m1/contract.ts`. Testids: `apps/desktop/src/test/m1/testids.ts`.

## Why

xterm.js draws the terminal to a canvas (WebGL) and, in the DOM fallback, to rows that are hard to query reliably. Playwright and WebdriverIO therefore cannot read terminal text from the DOM. The UI also keeps the pane tree, renderer choice and (later) recorder state in Zustand/JS objects that tests cannot see. A small, read-only test API plus stable `data-testid` names make the stubs deterministic on all three engines.

## Availability

- Exposed only when the build is a DEV or test build (`import.meta.env.DEV || import.meta.env.MODE === "test"` for the web UI; `cfg!(debug_assertions)` / a `test-hooks` Cargo feature for the Tauri binary used by tauri-driver).
- Never present in release builds. CI runs `npm run check:test-hooks-stripped` after a production Vite build and fails if `__RXTERM_TEST__` or `installTestHooks` appear under `apps/desktop/dist`.
- Read-only, except `simulateWebglContextLoss`, which only exists in test builds.
- Must not log or expose clipboard contents beyond what the user selected.

## `window.__RXTERM_TEST__`

| Member | Returns | Used for |
|---|---|---|
| `version` | `1` | Contract version; bump on breaking change |
| `getOs()` | `"windows" \| "linux" \| "macos"` | OS the shortcut resolver uses |
| `listPanes()` | `string[]` | Pane ids in layout order |
| `getActivePaneId()` | `string \| null` | Focused pane (SPL-04) |
| `getBufferText(paneId?, { includeScrollback? })` | `string` | Terminal text (TERM-01, TERM-02, TERM-15) |
| `getBuffer(paneId?)` | `BufferSnapshot` | Alternate screen, bracketed paste, scrollback, sizes |
| `getSelectionText(paneId?)` | `string` | Copy tests (CLP-01) |
| `getTerminalSize(paneId?)` | `{ cols, rows }` | Resize and zoom |
| `getActiveRenderer(paneId?)` | `"webgl" \| "dom"` only | WebGL default and DOM fallback (canvas not used; contract forbids other values) |
| `getLoadedAddons(paneId?)` | `("webgl" \| "fit" \| "search" \| "web-links" \| "unicode11" \| "clipboard")[]` | Addon set (no canvas) |
| `simulateWebglContextLoss(paneId?)` | `void` | Calls `WEBGL_lose_context` (ADD-02) |
| `getPaneTree()` | `WorkspaceSnapshot` | Tabs / nested splits |
| `getPaneNames()` | `{ paneId, tabId, name, autoName, shell, cwd, renamed }[]` | Auto names / rename |
| `getRecorderState()` | `{ available, flightRecorder, manualRecording }` | M1: `available: false`, `flightRecorder: "off"` |
| `getSearchState(paneId?)` | search UI snapshot | SRCH-*, ADD-03 |
| `getSettings()` | effective settings | e.g. `appearance.theme === "system"`, `terminal.exitBehavior` |
| `getThemeId()` | resolved palette id | Theme switching / follow OS |
| `getIpcLog()` | `{ cmd, args, at }[]` | Optional; Playwright mock may record itself |
| `flush(paneId?)` | `Promise<void>` | After pending `term.write` parses |

`paneId` defaults to the active pane. See `contract.ts` for full snapshot shapes.

`direction: "row"` = side by side (vertical divider), `"column"` = stacked (M1 spec §5.1).

## `data-testid` names

See `apps/desktop/src/test/m1/testids.ts` (`TESTIDS`). Required names include `rx-app`, `tab-bar`, `pane`, `pane-exited`, `search-*`, paste-warning / settings / command-palette / status-bar / `renderer-indicator`, and the rest listed in Frontxie's contract.

## `data-*` attributes

`data-pane-id`, `data-tab-id`, `data-active`, `data-renderer`, `data-theme`, `data-os`, `data-profile-id`, `data-session-state`.

## IPC names the mocked backend assumes (M1 spec §4.3, T05)

Commands: `session_spawn`, `session_attach` (Tauri `Channel`), `session_write`, `session_resize`, `session_ack`, `session_kill`, `profiles_list`, `settings_get`, clipboard read/write.
Events: `session_exit { sessionId, exitCode, signal }`, `session_spawn_failed`, `settings_changed`.
