# RXTerm V2 M1: test-hook contract

Prepared by Frontxie (front-end QA), 25 Dec 2026 (IST). **Adopted** for T05/T07/T15 and other UI tasks (aligned with `docs/specs/m1-spec.md`).
Type definitions: `apps/desktop/src/test/m1/contract.ts`. Testids: `apps/desktop/src/test/m1/testids.ts`.

## Why

xterm.js draws the terminal to a canvas (WebGL) and, in the DOM fallback, to rows that are hard to query reliably. Playwright and WebdriverIO therefore cannot read terminal text from the DOM. The UI also keeps the pane tree, renderer choice and (later) recorder state in Zustand/JS objects that tests cannot see. A small, read-only test API plus stable `data-testid` names make the stubs deterministic on all three engines.

## Availability

- Exposed only when the build is a DEV or test build (`import.meta.env.DEV || import.meta.env.MODE === "test"` for the web UI; `cfg!(debug_assertions)` / a `test-hooks` Cargo feature for the Tauri binary used by tauri-driver).
- Never present in release builds. Spec §11.4 release check (C40): CI builds the release frontend (and later the release Tauri binary) and fails if either contains the string `__RXTERM_TEST__`. Today CI runs `npm run check:test-hooks-stripped` after a production Vite build and fails if `__RXTERM_TEST__` or `installTestHooks` appear under `apps/desktop/dist`. An automated check confirms `window.__RXTERM_TEST__` is `undefined` in the release build and present in DEV/test builds.
- Read-only, except `simulateWebglContextLoss`, which only exists in test builds.
- Must not log or expose clipboard contents beyond the user's selection.

## `window.__RXTERM_TEST__`

| Member | Returns | Used for |
|---|---|---|
| `version` | `1` | Contract version; bump on breaking change |
| `getOs()` | `"windows" \| "linux" \| "macos"` | OS the shortcut resolver uses |
| `listPanes()` | `string[]` | Pane ids in layout order |
| `getActivePaneId()` | `string \| null` | Focused pane (SPL-04) |
| `getBufferText(paneId?, { includeScrollback? })` | `string` | Terminal text; lines joined with `\n`, trailing spaces trimmed, wrapped lines joined (TERM-01, TERM-02, TERM-15) |
| `getBuffer(paneId?)` | `BufferSnapshot`: `cols, rows, lines, scrollback, cursor{x,y}, altScreen, bracketedPaste, viewportY, baseY` | Alternate screen (TERM-04), bracketed paste (CLP-05), scrollback cap (TERM-09), sizes (TERM-08) |
| `getSelectionText(paneId?)` | `string` | Copy tests (CLP-01) |
| `getTerminalSize(paneId?)` | `{ cols, rows }` | Resize and zoom (TERM-08, THM-06) |
| `getActiveRenderer(paneId?)` | `"webgl" \| "dom"` | Spec §4.2 and §11.4: WebGL first, DOM fallback after context loss or when WebGL is unavailable (TERM-11, ADD-02, C24). No canvas renderer: `@xterm/addon-canvas` is not used. Ligatures force `dom` (§4.2) |
| `getLoadedAddons(paneId?)` | `("webgl" \| "fit" \| "search" \| "web-links" \| "unicode11" \| "clipboard")[]` | Addon set: webgl, fit, search, web-links, **unicode11**, clipboard (ADD-01, ADD-04). No `canvas` (ADD-06). M1 uses `@xterm/addon-unicode11` (not unicode-graphemes). Graphemes may land later as an experimental setting; if that addon is ever loaded, report the addon actually loaded |
| `simulateWebglContextLoss(paneId?)` | `void` | Calls `WEBGL_lose_context` on the pane's WebGL canvas (ADD-02) |
| `getPaneTree()` | `WorkspaceSnapshot`: tabs with `root` pane tree (`leaf` / `split` with `direction`, `children`, `sizes`), `activeTabId`, `activePaneId`, `zoomedPaneId` | Tabs, nested splits, split direction, per-tab layout (TAB-*, SPL-*) |
| `getPaneNames()` | `{ paneId, tabId, name, autoName, shell, cwd, renamed }[]` | Spec pane naming. `name` is the displayed name: `"<shell> · <cwd basename>"` (space, U+00B7 MIDDLE DOT, space), e.g. `pwsh · api`, plus duplicate suffixes ` (2)`, ` (3)`, or the sticky `customName` after a user rename. `autoName` is the auto name including any duplicate suffix. `shell` is the short shell label (`pwsh`, `powershell`, `cmd`, `bash`, `zsh`, `fish`; WSL: the distro name, e.g. `Ubuntu`; custom profile: executable basename without extension). `cwd` is the **starting cwd** in M1 (live cwd is M2) — the QA mock takes this from the **`session_spawn` IPC response**, so that response must include `cwd`. Home shows as `~` (WSL: the Linux home). A filesystem root shows the root itself (`/`, `C:\`). Duplicates are numbered in creation order across all panes of the window (per window, not globally) and renumbered when a duplicate closes, except sticky renames. `renamed` is true after a user rename; a sticky rename is never overwritten by auto-naming, renumbering or a shell restart (SPL-13..SPL-16, SPL-21, C35..C37) |
| `getRecorderState()` | `{ available, flightRecorder: "off" \| "on", manualRecording }` | In M1 `available: false`, `flightRecorder: "off"`. Extended in M3/M4 (recorder off by default; bug capture ruling Q1) |
| `getSearchState(paneId?)` | `{ open, query, resultIndex, resultCount, caseSensitive, wholeWord, regex }` | Search navigation and counts (SRCH-02, SRCH-03, ADD-03) |
| `getSettings()` | effective settings object | Defaults (spec §11.4, C39): `appearance.theme === "system"` (THM-13) and `terminal.exitBehavior === "keepOpen"` (EXIT-04). `terminal.exitBehavior` is `keepOpen` \| `closeOnSuccess` \| `close`. Keybindings (T23) are a WT-style **array** of `{ keys, command, args? }` (see `spec/settings-1.schema.json`) |
| `getThemeId()` | resolved theme id, e.g. `"rx-dark"` | Theme switching and follow OS (THM-02, THM-07, THM-11) |
| `getIpcLog()` | `{ cmd, args, at }[]` | Optional in the real app; the Playwright mock records calls itself |
| `flush(paneId?)` | `Promise<void>` | Resolves after pending `term.write` calls are parsed, so reads are not racy |

`paneId` defaults to the active pane. See `contract.ts` for full snapshot shapes.

### Snapshot shapes (short)

```ts
type PaneNode =
  | { kind: "leaf"; paneId; sessionId; shell; cwd: string | null; name; autoName; customName?; focused; state; exitCode? }
  | { kind: "split"; paneId; direction: "row" | "column"; children: PaneNode[]; sizes: number[] };
interface Tab { tabId; title; customTitle?; active; activePaneId; zoomedPaneId?; root: PaneNode }
interface Workspace { tabs: Tab[]; activeTabId: string }
// getPaneNames()/getPaneTree() describe the window the hook runs in; duplicate numbering is per window.
```

`direction: "row"` = side by side (vertical divider), `"column"` = stacked, as in M1 spec §5.1.

## `data-testid` names

| testid | Element | Notes |
|---|---|---|
| `rx-app` | app root | carries `data-theme` (resolved theme) and `data-os` |
| `title-bar` | title bar | WIN-01 |
| `tab-bar` | tab list | `role="tablist"` |
| `tab` | one tab | `role="tab"`, `aria-selected`, `data-tab-id`, `data-active` |
| `tab-title` | tab label | |
| `tab-close` | tab close button | accessible name, e.g. "Close tab" |
| `tab-rename-input` | inline tab rename field | |
| `new-tab-button` | "+" | accessible name |
| `profile-menu-button` | dropdown next to "+" | |
| `profile-menu` | profile dropdown | `role="menu"` |
| `profile-item` | one profile | `data-profile-id` |
| `pane` | one terminal pane | `data-pane-id`, `data-active="true\|false"`, `data-renderer`, `data-session-state` |
| `pane-header` | pane header (if shown) | |
| `pane-name` | pane name (auto or custom) | SPL-13, SPL-14 |
| `pane-rename-input` | inline pane rename field | |
| `pane-error` | inline spawn error | PRO-03 |
| `pane-error-choose-profile` | "Choose another profile" action | |
| `pane-exited` | exited-state message + hint | "[process exited with code N]" + "press Enter to restart, Ctrl+Shift+W to close" (EXIT-01) |
| `split-divider` | divider between panes | `role="separator"` |
| `split-limit-hint` | hint when a split is refused | |
| `search-bar`, `search-input`, `search-count`, `search-next`, `search-prev` | search UI | |
| `search-toggle-case`, `search-toggle-word`, `search-toggle-regex` | search option toggles | `aria-pressed` |
| `search-close`, `search-error` | search close button, regex error | |
| `paste-warning-dialog` | paste warning | `role="dialog"`, `aria-modal="true"`, labelled |
| `paste-warning-preview`, `paste-warning-line-count` | dialog content | |
| `paste-warning-paste`, `paste-warning-one-line`, `paste-warning-cancel` | dialog buttons | |
| `close-confirm-dialog` | close confirmation | |
| `terminal-context-menu` | right-click menu | `role="menu"` |
| `link-hint` | link target hint | |
| `settings-view`, `settings-error-banner`, `settings-open-file`, `settings-theme-select` | settings | |
| `command-palette`, `command-palette-input`, `command-palette-item` | palette | |
| `status-bar`, `renderer-indicator` | status area | `renderer-indicator` carries `data-renderer` |

Also exported as `TESTIDS` in `apps/desktop/src/test/m1/testids.ts`.

## `data-*` attributes

`data-pane-id`, `data-tab-id`, `data-active`, `data-renderer`, `data-theme`, `data-os`, `data-profile-id`, `data-session-state`.

## IPC names the mocked backend assumes (M1 spec §4.3, T05)

Commands: `session_spawn`, `session_attach` (with a Tauri `Channel` argument), `session_write`, `session_resize`, `session_ack`, `session_kill`, `profiles_list`, `settings_get`, clipboard read/write.

**`session_spawn` response** must include at least `{ sessionId, cwd }` (plus any other fields T05 defines). The QA mock takes the starting cwd for pane auto-names from that `cwd` field.

Events: `session_exit { sessionId, exitCode, signal }`, `session_spawn_failed`, `settings_changed`.

If the T05/T22 PRs choose other names, update `COMMANDS` in `e2e/playwright/fixtures/tauri-mock.ts`.
