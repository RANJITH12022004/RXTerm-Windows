# RXTerm V2: Milestone 1 (M1) Specification, Terminal Core

Prepared 25 Dec 2026 (IST) for Ranjith Kumar Dasari. Project manager: Roxxie.

**Status:** approved for implementation (PM decisions recorded below). Spec text from Maxxie, with open questions resolved by Ranjith / Roxxie.

**Sources:**
- `/workspace/rxterm-v2/plan-final.md`: the merged plan. Its decisions table and M0–M9 milestones are authoritative.
- `/workspace/rxterm-v2/plan-maxxie.md` and `/workspace/rxterm-v2-plan/bixxie-plan.md`: the input plans.
- V1 tree in this repository (`renderer/`, `electron/`, `backend/`): reference only.

**Repo context:** the GitHub repository is being renamed from `RXTerm-Windows` to `RXTerm` (GitHub will redirect). One repo covers Windows, Linux and macOS. Do **not** hardcode the old name in new docs or code. Prefer `RXTerm` / `RANJITH12022004/RXTerm`. History rewrite of `main`/`v2` is complete; feature-branch PRs into `v2` are allowed. Never push `main`/`v2` directly and never force-push those branches.

### PM decisions (apply throughout this document)

1. **Keybindings:** Windows Terminal style — `Ctrl+Shift+T` / `Ctrl+Shift+W` (and related chords in §5.2). Plain `Ctrl+W` / `Ctrl+T` must reach the shell (readline delete-word / transpose). On macOS use `Cmd+T` / `Cmd+W`.
2. **Minimum Windows:** Windows 10 **1809** (build **17763**, ConPTY baseline). Primary target is Windows 11. Keep the drain / close-on-separate-thread ConPTY shutdown fix from §15 / §3.6.
3. **Session restore:** **not in M1**; deferred to **M2**.
4. **Settings format:** **JSON with comments (JSONC)**, plus a JSON Schema for editor autocomplete.
5. **Repo layout:** keep the existing **M0** layout on `v2`. Map §2.1 paths onto it (see §2.2).
6. **Ligatures:** off by default (§4.4).
7. **Search:** open with `Ctrl+Shift+F` (Windows/Linux) / `Cmd+F` (macOS). In the search bar: **Enter** = next match, **Shift+Enter** = previous match, **Esc** = close and return focus to the pane (also F3 / Shift+F3 as aliases).
8. **Themes:** built-in modes are **dark**, **light**, and **follow-OS**. Default is **follow-OS** (`appearance.theme: "system"`).
9. **Shell exit UI:** `terminal.exitBehavior` = **`keepOpen`** (default) | **`closeOnSuccess`** | **`close`**. Default keepOpen shows `[process exited with code N]` and `Enter to restart, Ctrl+Shift+W to close` (macOS: `Cmd+W`). `closeOnSuccess` auto-closes only when exit code is 0; `close` always auto-closes.
10. **Splits / focus / resize:** `Alt+Shift+=` side by side, `Alt+Shift+-` stacked. Focus: **Ctrl+Alt+Arrow** on Windows/Linux (plain **Alt+Arrow** must reach the shell); **Cmd+Option+Arrow** on macOS. Resize: **Ctrl+Shift+Alt+Arrow** (Win/Linux); **Cmd+Ctrl+Arrow** (macOS). macOS splits: **Cmd+D** / **Cmd+Shift+D**. All remappable in settings.
11. **Renderer:** **WebGL → DOM** (no canvas addon; deprecated and removed in xterm 6). Context loss or missing WebGL2 falls back to DOM.
12. **Pane auto-name:** `"<shell> · <cwd basename>"` (home → `~`); duplicates get ` (2)`, ` (3)` numbered **per window** (across tabs). User rename sticks. M1 uses the starting cwd; live updates on `cd` arrive in M2 with shell integration. **WSL** panes use the **distro name** as the shell label (e.g. `Ubuntu · api`).
13. **Test hooks:** expose `window.__RXTERM_TEST__` and the `data-testid` contract only in DEV/test builds; strip from release and assert in CI (see `docs/TEST-HOOKS.md`). `getActiveRenderer` returns only `"webgl" | "dom"`.
14. **Last tab:** closing the last tab **closes the window**.
15. **Settings UI writes:** preserve JSONC comments and formatting via `jsonc-parser` `modify` / `applyEdits` (never a naïve stringify rewrite).
16. **Windows ConPTY:** bundle pinned NuGet **`Microsoft.Windows.Console.ConPTY` `1.25.261218001`** (`conpty.dll` + `OpenConsole.exe`, MIT); verify SHA-256 at build time; sideload via `portable-pty`; fall back to system ConPTY with a log line naming which is in use.

---

## 0. Mandatory rules

These rules apply to every task in section 14 and to every agent that works on RXTerm V2.

1. **Auto mode only.** Any development done through Cursor or a cloud agent runs in **Auto mode only**. Never switch to or select a specific model. Billing matters a lot to Ranjith. Any run that is not in Auto mode is stopped and restarted in Auto.
2. **CSS-only animation.** Motion uses CSS transitions and animations only, on `opacity` and `transform`, lasting 120–200 ms, and honours `prefers-reduced-motion`. Plan-final allows the Web Animations API only where CSS cannot do the job. **GSAP, Anime.js, Barba.js and Motion are banned.** CI fails if any of them appears in the dependency tree or lockfiles.
3. **Commit authorship.** Every commit is authored and committed as:
   ```
   RANJITH12022004 <122893092+RANJITH12022004@users.noreply.github.com>
   ```
   Commit messages must contain **no AI co-author lines** and no `Co-authored-by:` trailers of any kind. Set both author and committer, for example:
   ```
   git config user.name  "RANJITH12022004"
   git config user.email "122893092+RANJITH12022004@users.noreply.github.com"
   ```
   Before pushing, check with `git log --format='%an <%ae> | %cn <%ce>' <base>..HEAD` and `git log --format=%B <base>..HEAD | grep -i co-authored-by`, which must print nothing.
4. **No direct pushes to trunk.** Nothing is merged or released without Ranjith's approval (plan-final §7). Work on feature branches with PRs into `v2`. Do not push `main`/`v2` directly; do not force-push those branches.
5. **V1 stays read-only.** V1 content in this repository is reference only.
6. **Keep the PM in the loop.** Roxxie tracks M0–M9. Report task completion, blockers and evidence to Roxxie.

---

## 1. Scope

### 1.1 What plan-final says M1 covers

From plan-final §7:

> **M1 Terminal core.** Deliverables: PTY/ConPTY sessions, xterm.js rendering, tabs, nested splits, profiles (pwsh, Windows PowerShell, cmd, WSL, Git Bash), copy/paste with multi-line warning, search, links, settings, themes, bundled fonts. Acceptance criteria: PowerShell, cmd and WSL work, including full-screen apps, Unicode and emoji; VT compatibility fixtures pass; 10 tabs stable for 1 hour; startup and latency measured. Depends on M0.

Bixxie's M1 acceptance criteria add: "no GSAP/Anime/Barba in dependency tree; cold start measured and recorded." Bixxie's P0 list also includes bracketed paste, configurable scrollback, a command palette, and keyboard shortcuts. **Session restore is deferred to M2** (PM decision).

### 1.2 In scope for M1

| Area | M1 deliverable |
|---|---|
| PTY | `crates/rx-pty` wrapping `portable-pty` 0.9: spawn, resize, I/O, shutdown, exit status, env and cwd, on ConPTY (Windows; bundled NuGet sideload with system fallback) and openpty (Linux, macOS) |
| Rendering | xterm.js with the WebGL addon, falling back to DOM (no canvas); fit, unicode11, web-links, search and clipboard addons |
| IPC | Binary PTY output over a Tauri 2 `Channel`, batched; input through commands; credit-based backpressure |
| Layout | Tabs, nested horizontal and vertical splits, focus movement, drag reorder |
| Profiles | Auto-detected shell profiles per OS, plus custom profiles |
| Clipboard | Copy, paste, bracketed paste, multi-line and control-character paste warnings, OS clipboard behaviour |
| Search | Scrollback search with match navigation and options |
| Links | Clickable URLs (web-links addon), opened through the OS only after validation |
| Settings | Versioned **JSONC** settings file per OS, JSON Schema, validation, hot reload, settings UI |
| Themes | Theme format, built-in themes, CSS-only transitions |
| Fonts | Bundled monospace fonts, no CDN; ligatures **off by default** |
| Tests | VT conformance fixtures, PTY integration tests, per-OS acceptance tests |
| Performance | Benchmark harness and recorded baseline for startup, keystroke-to-glyph, throughput and memory |

### 1.3 Out of scope for M1 (later milestones)

- Shell integration (OSC 133/7/633), command log: **M2**.
- **Session restore** (tabs, layout, cwd after restart): **M2** (PM decision).
- **Headless VT model** (`alacritty_terminal` / buffer queries): **M2**. A separate engineer owns `crates/rx-vt-api` (`VtView` trait: feed/resize, `line_at_mark`, `cursor_line`, `clean_text`, `scrollback_depth`, generation counter, plus `StubVt`) and related `rx-history` schema PRs into `v2`. **M1 must not define a conflicting VT abstraction or crate name**; M2 implements `VtView`. Rebase M1 branches onto `v2` if those PRs land first.
- Flight recorder, recording, replay: **M3**. M1 only leaves a tap point in the output path (see §3.4).
- Redaction, RXS export, bug capture: **M4**. Command learning: **M5**. AI: **M6**. MCP, signing, accessibility audit: **M7**.
- SSH profiles: **M9**.
- Linux and macOS **completion and polish** is M9, but plan-final decision 17 says CI builds all three OSes from M0. M1 code must compile and pass its automated tests on Windows, Linux and macOS, and the per-OS acceptance tests in §13 run on all three. Platform polish (packaging details, native menus, IME edge cases) can wait for M9.

### 1.4 Dependencies on M0

M1 assumes M0 delivered: the Tauri 2 + React 19 + TypeScript + Vite skeleton, the Rust workspace layout (`apps/desktop/`, `crates/*`, `spec/`, `docs/adr/`, `fixtures/`), the CI matrix, and ADRs. That layout is present on `v2`. Tasks T01–T02 extend it; they do not recreate the skeleton.

---

## 2. Architecture for M1

```
┌──────────────────────────── RXTerm V2 (Tauri 2) ─────────────────────────────┐
│ WebView (WebView2 / WKWebView / WebKitGTK)        │ Rust core                 │
│  React 19 + TS + Vite, Zustand                   │                           │
│   ├─ TabBar, SplitTree, PaneView                 │  ├─ session manager       │
│   ├─ xterm.js per pane                           │  │   (sessions, profiles) │
│   │   + webgl → DOM, fit, search,                │  ├─ rx-pty                │
│   │     web-links, unicode11, clipboard          │  │   portable-pty 0.9      │
│   ├─ OutputPump (batching, credits)  ◄───────────┼──┤   ConPTY / openpty      │
│   ├─ Keybinding dispatcher                       │  ├─ output fan-out        │
│   ├─ Settings + theme engine (CSS variables)     │  │   → UI channel         │
│   └─ Search bar, paste warning dialog            │  │   → tap (M2/M3 later)  │
│         ▲ Tauri IPC: Channel<ArrayBuffer> out    │  ├─ settings store        │
│         │ commands: write, resize, spawn, kill   │  │   (JSONC file + watch) │
│         └──────────────────────────────────────► │  └─ profile detection     │
└──────────────────────────────────────────────────────────────────────────────┘
```

Principles carried from plan-final:
- The Rust core owns the PTY. Output is tapped in Rust before it reaches the UI, so later recording does not depend on the renderer.
- No loopback HTTP or WebSocket servers. All communication uses Tauri IPC with minimal capabilities and a strict CSP.
- React renders chrome only. Terminal output is drawn by xterm.js and never passes through React state.

### 2.1 Proposed module layout (logical)

```
apps/desktop/
  src-tauri/src/
    main.rs, lib.rs
    commands/{session.rs, clipboard.rs, settings.rs, profiles.rs}
    sessions.rs            # session registry, output pumps
    settings/{mod.rs, schema.rs, watch.rs, migrate.rs}
    profiles/{mod.rs, detect_windows.rs, detect_unix.rs}
  src/
    terminal/{TerminalPane.tsx, renderer.ts, outputPump.ts, clipboard.ts, search.ts, links.ts}
    layout/{TabBar.tsx, SplitTree.tsx, splitModel.ts, focus.ts}
    keybindings/{dispatcher.ts, defaults.ts, parse.ts}
    settings/{SettingsView.tsx, settingsStore.ts, schema.ts}
    themes/{themeEngine.ts, builtin/*.json}
    styles/{tokens.css, motion.css}
crates/rx-pty/             # PTY abstraction, platform quirks, tests
fixtures/vt/               # recorded escape-sequence fixtures + expected grids
fixtures/pty/              # scripted shell sessions
bench/                     # benchmark scripts and baselines
docs/adr/
docs/specs/                # this file and later milestone specs
```

### 2.2 Mapping onto the existing M0 layout (PM decision)

Keep the M0 tree on `v2`. Map §2.1 onto it as follows:

| §2.1 path | M0 location |
|---|---|
| `apps/desktop/` (Tauri + React) | `apps/desktop/` (existing) |
| `apps/desktop/src-tauri/src/lib.rs` | `apps/desktop/src-tauri/src/lib.rs` (extend) |
| `commands/*`, `sessions.rs`, `settings/*`, `profiles/*` | new modules under `apps/desktop/src-tauri/src/` |
| Frontend `src/terminal`, `layout`, … | new folders under `apps/desktop/src/` (M0 has `App.tsx`, `styles.css`, tests) |
| `crates/rx-pty` | `crates/rx-pty` (stub today; implement in T02+) |
| Other crates (`rx-vt`, `rx-shellint`, …) | remain stubs until later milestones |
| `fixtures/` | `fixtures/` (add `vt/`, `pty/`) |
| `docs/adr/` | `docs/adr/` |
| `spec/` (RXS, schemas) | `spec/` — add `settings-1.schema.json` here |
| `bench/` | create at repo root when T27 lands |

Do not invent a parallel app root. V1 paths (`renderer/`, `electron/`, …) stay untouched.

---

## 3. PTY and ConPTY via portable-pty

### 3.1 Crate and API

Use `portable-pty` **0.9.x** (from WezTerm), as named in plan-maxxie §3.3. The API below was checked against docs.rs for 0.9.0:

- `native_pty_system() -> NativePtySystem`, which implements `PtySystem`.
- `PtySystem::openpty(PtySize { rows, cols, pixel_width, pixel_height }) -> PtyPair { master, slave }`.
- `SlavePty::spawn_command(CommandBuilder) -> Box<dyn Child + Send + Sync>`.
- `CommandBuilder`: program, args, `cwd`, `env`, `env_remove`, `env_clear`.
- `MasterPty`: `try_clone_reader()`, `take_writer()` (can be taken only once; dropping it sends EOF to the slave), `resize(PtySize)`, `get_size()`, `process_group_leader()`, `tty_name()`.
- `Child`: `try_wait()`, `wait()`, `process_id()`, plus `ChildKiller` for termination. **Assumption:** `ChildKiller::clone_killer()` exists in 0.9 so the kill handle can live apart from the wait thread. Verify when the crate is added; if not, keep the `Child` behind a mutex.

`rx-pty` hides `portable-pty` behind an RXTerm trait so tests can use a fake PTY and later platforms can be added:

```rust
pub trait PtySession: Send {
    fn write(&self, bytes: &[u8]) -> Result<(), PtyError>;
    fn resize(&self, size: TermSize) -> Result<(), PtyError>;
    fn kill(&self) -> Result<(), PtyError>;
    fn child_pid(&self) -> Option<u32>;
}
```

### 3.2 Session lifecycle

States: `Spawning → Running → Exiting → Exited → Closed`, plus `Failed` from `Spawning`.

**Spawn**
1. Resolve the profile (§6): executable, args, cwd, env overrides.
2. Validate cwd. If it does not exist or is not a directory, fall back to the user's home directory and report a non-fatal warning to the UI.
3. Open the PTY at the pane's current cols/rows. Pixel size is set to `cols × cell_width` and `rows × cell_height` when known, otherwise 0.
4. Build the environment (§3.7) and spawn.
5. On Unix, drop the slave handle in the parent right after spawn, so the master sees EOF/EIO when the child exits. **Assumption:** `portable-pty` does not keep the slave open itself; verify with an exit test.
6. Start the reader thread, writer thread and waiter thread (§3.4–§3.6).
7. Register the session and return a `session_id` (UUID or ULID) to the UI.

**Spawn failure** (missing executable, permission denied, ConPTY unavailable) leaves the pane open with an inline error showing the profile name, the resolved path and the OS error, plus a "Choose another profile" action. It must not crash the app or close other panes.

### 3.3 Resize

- The UI computes cols/rows with the fit addon and sends `session_resize(session_id, cols, rows, pixel_width, pixel_height)`.
- Clamp to at least 2×1 to avoid degenerate sizes. Ignore resizes that do not change cols/rows.
- Debounce resize storms (window drag, split drag) to about 30 ms trailing, but always apply the final size.
- Call `MasterPty::resize`. On Unix this updates the kernel window size and sends `SIGWINCH` to the foreground process group. On Windows it calls `ResizePseudoConsole`.
- Record every applied resize with a timestamp and a byte offset in the output stream, in an in-memory list. M3 needs this for replay; M1 only keeps it.
- **ConPTY resize quirk:** ConPTY repaints its screen buffer after a resize, so the output stream contains redraw sequences the child never wrote. Full-screen apps (vim, htop inside WSL) and PowerShell prompts can flicker or duplicate lines. M1 acceptance requires the final screen to be correct after resize; cosmetic flicker during resize is recorded as a known issue, not a failure. Later milestones normalize this with the headless `alacritty_terminal` model.

### 3.4 Output path and I/O threading

Per session:
- **Reader thread** (blocking `std::thread`): reads the master into a reusable buffer (64 KiB). Each chunk is timestamped with a monotonic clock and passed to the **output fan-out**.
- **Output fan-out:** sends the chunk to (a) the UI pump for that session and (b) a list of taps. In M1 the tap list is empty, but the interface exists so M2 (headless VT, shell integration) and M3 (flight recorder) can subscribe without changing `rx-pty`. Taps receive raw bytes plus the resize log. A slow tap must not block the reader; taps get their own bounded queue.
- **Unix EOF:** reading the master returns `Ok(0)` or `Err(EIO)` after the child exits, depending on the OS. Treat both as end of stream.
- **Windows EOF:** the output pipe closes when the pseudoconsole closes or the client disconnects.

### 3.5 Input path

- **Writer thread** per session with a bounded queue (for example 1 MiB). The UI sends input with `session_write(session_id, bytes)`, passed as raw bytes (Tauri command with a binary body or `Uint8Array`), never as a JSON string of escaped characters, to avoid encoding overhead and corruption.
- Writes are ordered. If the queue is full, the command awaits space (natural backpressure on paste).
- Encode keyboard input as UTF-8. xterm.js produces the correct escape sequences for keys; the core does not reinterpret them.
- On Unix, dropping the writer sends EOF (Ctrl+D semantics) to the slave. The writer is dropped only during shutdown.

### 3.6 Shutdown, process exit and exit codes

**Normal exit** (user types `exit` or the shell ends):
1. The waiter thread blocks on `Child::wait()`.
2. The reader drains remaining output until EOF.
3. The UI receives `session_exit { session_id, exit_code, signal }` **after** the last output bytes have been delivered, so the final lines are not lost.
4. Behaviour after exit follows `terminal.exitBehavior` (PM decision §0 item 9):
   - **`keepOpen` (default):** keep the pane and scrollback. Append `[process exited with code N]` and `Enter to restart, Ctrl+Shift+W to close` (macOS: `Cmd+W`). **Enter** restarts; the close keybinding closes the pane (and the tab if last pane).
   - **`closeOnSuccess`:** auto-close only when `exit_code === 0`; otherwise same as keepOpen.
   - **`close`:** always auto-close the pane after exit.

**Exit status mapping:** `portable-pty::ExitStatus` exposes `exit_code() -> u32`, `signal() -> Option<&str>` and `success()`. On Unix, report the signal name when the child was killed by a signal. On Windows, report the process exit code. Exit codes shown in the UI are informational in M1; per-command exit codes come from shell integration in M2.

**Closing a pane or tab** (user action):
1. Ask for confirmation if `terminal.confirmCloseRunning` is true and a foreground process other than the shell is running. **Assumption:** detecting a running child process needs platform code (Windows process tree via job object or process snapshot; Unix foreground process group via `process_group_leader()`). If detection is unreliable, confirm whenever the setting is on.
2. Try a graceful stop: on Unix send `SIGHUP` to the session (closing the master delivers SIGHUP to the controlling terminal's foreground group); on Windows close the pseudoconsole, which sends `CTRL_CLOSE_EVENT` to attached clients.
3. After a grace period (default 2 s), force kill through `ChildKiller`. On Windows, kill the whole process tree so child processes (`node`, `python`, WSL helpers) do not survive. **Assumption:** use a Windows Job Object with `KILL_ON_JOB_CLOSE` assigned at spawn. Check whether `portable-pty` already does this; if not, add it in `rx-pty`.
4. Join threads with a timeout; log and continue if a thread does not finish.

**App exit:** close every session with the same sequence, bounded by a total timeout (for example 5 s), then exit.

**Windows ConPTY close deadlock:** Microsoft documents that `ClosePseudoConsole` sends `CTRL_CLOSE_EVENT` and, on versions before Windows 11 24H2 (build 26100), waits until clients disconnect. If the output pipe is not drained, it can wait indefinitely, and it must not be called on the thread that reads the output unless the pipe is already closed. Therefore (**required**, PM decision to keep this fix):
- The reader thread keeps draining output until EOF during shutdown.
- The pseudoconsole is closed from a thread other than the reader.
- Shutdown tests run on Windows 10 (1809+) as well as Windows 11 where possible (§14 CI notes).
- **Assumption:** `portable-pty` 0.9 closes the pseudoconsole when the master is dropped. Verify its drop order; if it closes on the wrong thread, wrap the drop on a dedicated closer thread.

### 3.7 Environment and working directory

Base environment: inherit the app's environment, then apply:

| Variable | Value | Notes |
|---|---|---|
| `TERM` | `xterm-256color` (setting `terminal.term`) | Unix and WSL. ConPTY itself ignores TERM for Windows console apps. |
| `COLORTERM` | `truecolor` | |
| `TERM_PROGRAM` | `RXTerm` | Lets shell integration detect RXTerm in M2. |
| `TERM_PROGRAM_VERSION` | app version | |
| `RXTERM_SESSION_ID` | session id | Useful for later milestones. |
| `LANG` / `LC_CTYPE` | keep user value; if missing on Unix, use a UTF-8 locale (`C.UTF-8` on Linux if present, `en_US.UTF-8` on macOS) | Prevents mojibake. **Assumption:** locale availability differs by distro; check before setting. |

- Remove variables that would mislead child programs, such as another terminal's `TERM_PROGRAM` inherited from the launching environment. Remove Electron/Node leftovers only if present.
- Profile `env` overrides apply last.
- **cwd:** profile `cwd` if set, else the cwd of the pane being split or duplicated if `terminal.splitInheritsCwd` is true, else the home directory.
  - Unix cwd inheritance: read `/proc/<pid>/cwd` on Linux; on macOS use `proc_pidinfo` (`PROC_PIDVNODEPATHINFO`). **Assumption:** these are acceptable; if not, fall back to home.
  - Windows cwd inheritance is not reliably readable from another process without invasive inspection. Use OSC 7 cwd once M2 shell integration exists; until then, split panes start in the profile cwd or home. Marked as a known limitation.
- **WSL cwd:** pass `--cd ~` by default so WSL starts in the Linux home, not the Windows cwd translated to `/mnt/c/...`. Configurable per profile.
- **macOS login shell:** start the shell as a login shell (`-l` or argv[0] prefixed with `-`) so `/etc/zprofile` and path setup run, matching Terminal.app behaviour. Configurable per profile.

### 3.8 Windows ConPTY specifics

- ConPTY requires Windows 10 version **1809** (build **17763**) or later. **Minimum supported Windows version is 1809**; primary target is **Windows 11** (PM decision).
- ConPTY keeps its own screen buffer and re-emits VT sequences describing changes. Consequences: output can contain redraws, cursor repositioning and clears that the program did not emit; resize triggers repaints; some sequences may be normalized.
- Windows ships an inbox `conhost`-based ConPTY that can lag behind the open-source `conpty.dll` + `OpenConsole.exe` from the Windows Terminal project. **Decision for M1:** bundle pinned NuGet **`Microsoft.Windows.Console.ConPTY` `1.25.261218001`** (MIT) next to the executable. Build fetches the `.nupkg`, verifies **SHA-256** of the package and of `conpty.dll` / `OpenConsole.exe` (`third_party/conpty/manifest.json`, `scripts/fetch-conpty.mjs`), and stages the pair for `portable-pty` sideload. If the pair is missing, fall back to the system ConPTY and log which source is in use (`rx-pty: using bundled ConPTY …` / `rx-pty: using system ConPTY …`).
- `portable-pty` on Windows uses ConPTY (`LoadLibrary("conpty.dll")` then `kernel32`). RXTerm should refuse to start a session with a clear error on Windows older than 1809 rather than silently degrade.
- Ctrl+C: sent as byte `0x03` through the input pipe; ConPTY converts it to a console control event for Windows console apps.
- Encoding: ConPTY uses UTF-8 VT streams. Legacy apps that write OEM code pages can produce mojibake; record as a known limitation and test with `chcp 65001`.
- Console APIs vs VT: cmd.exe and PowerShell work through ConPTY. Git Bash (MSYS2 runtime) historically needed winpty; modern Git for Windows works with ConPTY, but this must be tested (§13).

### 3.9 Unix openpty specifics

- `portable-pty` uses `openpty`/`posix_openpt` on Linux and macOS, creates a new session, and makes the slave the controlling terminal.
- The slave starts in canonical mode with echo, as the kernel default. The shell or full-screen app changes termios itself.
- Window size changes send `SIGWINCH`.
- macOS default shell is zsh; many Linux distros default to bash. Detection reads the user's shell (§6).
- macOS App Sandbox is not used for M1 (direct distribution assumed). **Assumption.**

### 3.10 PTY tests

- Unit: state machine transitions, resize clamping and debounce, env construction, cwd fallback, exit status mapping.
- Integration (real PTYs, all OSes): spawn default shell; write `echo hello` and read `hello`; resize and check `stty size` (Unix) or `$Host.UI.RawUI.WindowSize` (PowerShell); exit code of `exit 3` is 3; killing a session ends the child and its descendants; spawn failure returns a structured error; 50 spawn/close cycles leak no threads or handles (compare handle/fd counts before and after).

---

## 4. Rendering: xterm.js with WebGL, IPC path, fonts

### 4.1 xterm.js setup

- Packages: `@xterm/xterm` and scoped addons (`@xterm/addon-webgl`, `@xterm/addon-fit`, `@xterm/addon-search`, `@xterm/addon-web-links`, `@xterm/addon-unicode11`, `@xterm/addon-clipboard`). **Do not use `@xterm/addon-canvas`** (deprecated; removed in xterm 6). Pin **5.5.x** (ADR 0006). V1 used xterm.js 5.5. **WebGL context loss or missing WebGL2 falls back to the DOM renderer.**
- One `Terminal` instance per pane. Options: `scrollback` from settings (default 10,000 lines), `allowProposedApi` only where an addon requires it, `cursorBlink` from settings, `macOptionIsMeta` from settings, `rightClickSelectsWord` off, `windowsPty` option set on Windows with the detected build number so xterm.js applies its ConPTY compatibility handling. **Assumption:** the `windowsPty` option exists in the pinned version.
- Unicode: M1 uses **`@xterm/addon-unicode11`** for emoji/CJK widths. **`@xterm/addon-unicode-graphemes` is not required in M1**; it may land later as an experimental setting. Test hooks report whichever unicode addon is actually loaded.

### 4.2 Renderer selection and fallback

Order: **WebGL → DOM** (no canvas).

1. Try `WebglAddon` first (default for `rendering.renderer: "auto"`).
2. If loading WebGL throws (no WebGL2, blocked GPU, software rendering failure), use the built-in DOM renderer.
3. On `WebglAddon.onContextLoss`: dispose the WebGL addon and fall back to **DOM**. Retry WebGL once after a delay (for example 5 s) if the loss looks transient, at most 3 times per pane lifetime, to avoid loops.
4. Surface the active renderer in diagnostics (status bar or about dialog) and via `window.__RXTERM_TEST__.getActiveRenderer` in DEV/test builds.
5. Settings can force `webgl` or `dom`.

Hidden panes (inactive tabs) may release their WebGL context to stay under the browser's context limit (commonly around 16 per page). Inactive tabs keep their `Terminal` and buffer but can drop the renderer addon and restore it on activation. Test with 10 tabs and several splits.

### 4.3 IPC data path between Rust and the webview

**Output (Rust → UI):**
- Each session gets a Tauri 2 `Channel` created by the UI when it attaches (`session_attach(session_id, channel)`).
- Payloads are **binary** (`ArrayBuffer` / `Uint8Array`), not JSON arrays of numbers and not base64. Tauri channels can deliver raw bytes; verify the binary path for the pinned Tauri version and measure it.
- **Batching:** the UI pump coalesces chunks for up to **4–8 ms** (plan-maxxie §3.2) or until **64 KiB** is accumulated, whichever comes first, then sends one message. Under light load (interactive typing), flush immediately if nothing was sent in the last frame, so echo latency is not padded by the batch window. Proposed rule: if the pump has been idle for more than 8 ms, send the next chunk at once; otherwise coalesce.
- Frame format: raw bytes. Resize and exit are separate events (`session_exit`, `session_resized`) ordered after the output that preceded them. If ordering across event types proves unreliable, prefix frames with a 1-byte type and 4-byte length. Decide during T05 with a test.

**Flow control (backpressure):**
- Credit-based. The core tracks `unacked_bytes` per session. The UI calls `term.write(data, callback)` and, in the callback (after xterm.js has parsed the data), sends `session_ack(session_id, bytes)`.
- High-water mark: **1 MiB** unacked per session. Above it, the pump pauses sending and buffers in Rust up to **8 MiB**. Above that, the reader thread stops reading the PTY, the OS pipe fills, and the child process blocks on write. This is the correct backpressure: memory stays bounded during `yes` or `cat huge.log`.
- Low-water mark: **256 KiB**. Below it, sending resumes.
- Hidden tabs still parse output (their buffer must stay correct) but may skip rendering; acks still flow.
- If the UI reloads (dev reload or crash recovery), the session keeps running in Rust. On reattach, M1 clears and resumes live output; restoring the screen from the headless model is an M2/M3 improvement. **Assumption.**

**Input (UI → Rust):** `session_write` command with binary payload. Keystrokes are small; no batching needed. Pastes are chunked by xterm.js `paste()`.

**Resize:** `session_resize` command, debounced in the UI (§3.3).

**Spawn:** `session_spawn` returns at least `{ sessionId, cwd }` where `cwd` is the **resolved starting cwd** after home fallback. The UI and the QA mock use that `cwd` for pane auto-names (`"<shell> · <basename>"`) in M1. Live cwd updates remain M2.

### 4.4 Fonts and ligatures

- **Bundled fonts only.** V1 loaded JetBrains Mono, Fira Code, Inter and Orbitron from Google Fonts at runtime, which needs the network and leaks a request. V2 ships font files in the app bundle and declares them with `@font-face`. CSP forbids remote font sources.
- Default terminal font: **JetBrains Mono** (V1's primary mono font), with fallbacks to the OS monospace font (Cascadia Mono on Windows, Menlo on macOS, DejaVu Sans Mono or the desktop default on Linux) and then `monospace`. Also bundle a symbols/emoji fallback only if needed; OS emoji fonts are used otherwise. Licence check: JetBrains Mono and Fira Code are under the SIL Open Font License; include licence files.
- Wait for fonts to load (`document.fonts.ready`) before the first fit, then refit, so cell metrics are correct.
- Settings: `font.family`, `font.size` (default 14), `font.lineHeight` (default 1.0–1.2), `font.weight`, `font.weightBold`, `font.letterSpacing`.
- Zoom: Ctrl+= / Ctrl+- / Ctrl+0 change font size (Cmd on macOS), refit, and resize the PTY.
- **Ligatures:** `@xterm/addon-ligatures` requires Node.js APIs and the canvas renderer, according to its README, so it does not fit a Tauri webview with WebGL. **Decision (confirmed):** ligatures are **off by default**. When `font.ligatures` is true, that pane uses the **DOM renderer**, where the browser shapes text and ligatures work with `font-variant-ligatures` / `font-feature-settings`. Show a note in settings that ligatures use the slower DOM renderer. Verify visually with Fira Code sequences (`=>`, `!==`, `->`).

### 4.5 Links

- `WebLinksAddon` makes URLs clickable. Open only `http://` and `https://` links, through the OS opener (Tauri opener plugin), and only on Ctrl+click (Cmd+click on macOS), to avoid accidental opens.
- Show the target URL in a tooltip or status hint before opening. Reject other schemes.
- File-path links are out of scope for M1.

---

## 5. Tabs and splits

### 5.1 Data model

```ts
type PaneId = string;
type TabId = string;

interface SessionRef {
  sessionId: string;
  profileId: string;
  title: string;          // from OSC 0/2 title, else profile name
  cwd?: string;           // known only when reported (M2 OSC 7) or at spawn
  state: "spawning" | "running" | "exited" | "failed";
  exitCode?: number;
}

interface LeafPane { kind: "leaf"; id: PaneId; session: SessionRef; }

interface SplitPane {
  kind: "split";
  id: PaneId;
  direction: "row" | "column";   // row = side by side (vertical divider); column = stacked
  children: PaneNode[];          // 2 or more
  sizes: number[];               // fractions summing to 1
}

type PaneNode = LeafPane | SplitPane;

interface Tab {
  id: TabId;
  title: string;                 // custom title if renamed, else active pane title
  customTitle?: string;
  color?: string;
  root: PaneNode;
  activePaneId: PaneId;
  zoomedPaneId?: PaneId;         // pane temporarily maximized within the tab
}

interface Workspace {
  tabs: Tab[];                   // ordered
  activeTabId: TabId;
}
```

Rules:
- The split tree lives in the UI (Zustand). The Rust core knows sessions only, not layout.
- Splitting a leaf replaces it with a split node containing the old leaf and a new leaf. If the parent split has the same direction, insert the new leaf as a sibling instead of nesting, which keeps the tree flat.
- Closing a leaf removes it; a split with one child is replaced by that child. Closing the last pane in a tab closes the tab. **Closing the last tab closes the window.**
- Minimum pane size: 10 columns × 3 rows. A split that would go below it is refused with a brief hint.
- Limits (settings): `tabs.maxTabs` default 32; `splits.maxPanesPerTab` default 16. V1 capped tabs at 8; V2 does not keep that cap.
- Each leaf owns its `Terminal` instance for its lifetime, even while hidden, so scrollback survives tab switches.
- Pane auto-names are uniquified **per window** (duplicate ` (2)`, ` (3)` across all tabs in that window). WSL profiles use the distro name as the shell label (e.g. `Ubuntu · api`).

### 5.2 Keybindings (PM decision: Windows Terminal style)

Bindings are configurable (§9). Defaults follow Windows Terminal conventions. Plain `Ctrl+T` / `Ctrl+W` are **not** bound by the app so they reach the shell.

| Action | Windows / Linux | macOS |
|---|---|---|
| New tab (default profile) | Ctrl+Shift+T | Cmd+T |
| New tab with profile picker | Ctrl+Shift+Space (dropdown on the "+" button) | Cmd+Shift+Space |
| Close pane (or tab if last pane) | Ctrl+Shift+W | Cmd+W |
| Next / previous tab | Ctrl+Tab / Ctrl+Shift+Tab | Cmd+Shift+] / Cmd+Shift+[ |
| Go to tab 1–8, last tab | Alt+1…Alt+8, Alt+9 | Cmd+1…Cmd+9 |
| Split right (side by side) | Alt+Shift+= (Ctrl+Shift+E V1 alias) | Cmd+D |
| Split down (stacked) | Alt+Shift+- (Ctrl+Shift+D V1 alias) | Cmd+Shift+D |
| Move focus between panes | Ctrl+Alt+Arrow | Cmd+Option+Arrow |
| Resize pane | Ctrl+Shift+Alt+Arrow | Cmd+Ctrl+Arrow |
| Zoom / unzoom pane | Ctrl+Shift+Z | Cmd+Shift+Enter |
| Copy / paste | Ctrl+Shift+C / Ctrl+Shift+V | Cmd+C / Cmd+V |
| Search | Ctrl+Shift+F | Cmd+F |
| Command palette | Ctrl+Shift+P | Cmd+Shift+P |
| Settings | Ctrl+, | Cmd+, |
| Font zoom in / out / reset | Ctrl+= / Ctrl+- / Ctrl+0 | Cmd+= / Cmd+- / Cmd+0 |

Notes:
- V1 used Ctrl+T for a new tab and Ctrl+W to close a tab. Those are **not** app defaults in V2 (PM decision): shells and readline use Ctrl+W (delete word) and programs use Ctrl+T (transpose). Users may rebind in settings.
- V1 used Ctrl+Shift+T for settings; V2 uses it for a new tab, matching Windows Terminal and browsers. Settings open with Ctrl+, / Cmd+,.
- Ctrl+Shift+B is reserved for bug capture (M4, proposed in plan-final).
- The dispatcher runs in the capture phase before xterm.js, and uses `event.code` so layouts do not change bindings. Keys that are not bound app actions are passed to the terminal unchanged.
- On macOS, **Cmd** replaces Ctrl+Shift for app shortcuts (`Cmd+T` / `Cmd+W` / `Cmd+D` / `Cmd+Shift+D`); **plain Ctrl** always passes to the shell. Focus uses **Cmd+Option+Arrow**; resize uses **Cmd+Ctrl+Arrow**. On Windows/Linux, plain **Alt+Arrow** must reach the shell (word-jump); pane focus is **Ctrl+Alt+Arrow**.

### 5.3 Focus

- Exactly one pane has keyboard focus. Focus is shown by a CSS border or accent line on the active pane (opacity/colour transition, 120–150 ms).
- Clicking a pane focuses it. Switching tabs focuses that tab's `activePaneId`.
- Closing the focused pane moves focus to the nearest sibling, preferring the previous sibling.
- Moving focus directionally uses pane rectangles: choose the closest pane in that direction.
- Dialogs (paste warning, close confirmation) trap focus and return it to the previously focused pane.
- Search bar focus: opening search focuses the search input; Escape closes it and returns focus to the pane.
- When the window regains focus, restore focus to the active pane unless a dialog is open.

### 5.4 Tab bar and drag

- Tab bar shows title, profile icon (optional), colour, and a close button. Middle-click closes a tab.
- Drag to reorder tabs. Dragging a pane to another tab is out of scope for M1.
- Double-click a tab to rename it.
- "+" opens the default profile; a dropdown next to it lists profiles.
- Motion is CSS only (opacity/transform). No FLIP animations from GSAP, which V1 used for tab reorder.

### 5.5 Session restore

**Deferred to M2** (PM decision). M1 does not restore tabs, layout, cwd or scrollback after restart. The settings key `session.restoreLayout` may exist as `false` / ignored until M2.

---

## 6. Shell profiles per OS

### 6.1 Profile schema

```jsonc
{
  "id": "pwsh",                    // stable, unique
  "name": "PowerShell 7",
  "source": "detected",            // detected | custom | builtin
  "os": ["windows"],
  "command": "C:/Program Files/PowerShell/7/pwsh.exe",
  "args": ["-NoLogo"],
  "cwd": null,                     // null = home / inherited
  "env": {},
  "icon": "pwsh",
  "color": null,
  "hidden": false,
  "loginShell": false              // Unix
}
```

Settings keys: `profiles.list` (custom and overrides), `profiles.default` (profile id), `profiles.hiddenDetected` (ids of detected profiles the user hid). Detected profiles are recomputed at startup and are not written to the settings file unless overridden.

### 6.2 Detection: Windows

| Profile | Detection | Launch |
|---|---|---|
| PowerShell 7+ (`pwsh`) | `pwsh.exe` on `PATH`; `%ProgramFiles%\\PowerShell\\7\\pwsh.exe`; Microsoft Store app execution alias `%LOCALAPPDATA%\\Microsoft\\WindowsApps\\pwsh.exe` | `pwsh.exe -NoLogo` |
| Windows PowerShell 5.1 | `%SystemRoot%\\System32\\WindowsPowerShell\\v1.0\\powershell.exe` | `powershell.exe -NoLogo` |
| Command Prompt | `%ComSpec%` or `%SystemRoot%\\System32\\cmd.exe` | `cmd.exe` |
| WSL distros | Run `wsl.exe --list --quiet` with a timeout (about 3 s). Output is **UTF-16LE**; decode it, strip NULs, CR and BOM, drop empty lines. Skip if `wsl.exe` is missing or returns an error. Optionally read distro names from `HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Lxss` to avoid starting WSL. Profile display name and pane **shell label** are the distro name (e.g. pane title `Ubuntu · api`), not `wsl` / `bash`. | `wsl.exe -d <distro> --cd ~` |
| Git Bash | `git.exe` on `PATH` (then `..\\bin\\bash.exe` relative to `cmd`); `%ProgramFiles%\\Git\\bin\\bash.exe`; `%ProgramFiles(x86)%\\Git\\bin\\bash.exe`; `%LOCALAPPDATA%\\Programs\\Git\\bin\\bash.exe`; registry `HKLM\\SOFTWARE\\GitForWindows\\InstallPath` | `bash.exe -i -l` |
| Default profile | `profiles.default` if set; otherwise pwsh if installed, else Windows PowerShell | |

Detection runs in the background at startup with timeouts, so a slow WSL never delays the first prompt. The profile dropdown updates when detection finishes.

### 6.3 Detection: Linux and macOS

| Profile | Detection | Launch |
|---|---|---|
| User's login shell | `$SHELL`; on macOS also the directory service record if `$SHELL` is empty. **Assumption:** `dscl . -read ~/ UserShell` is acceptable. | login shell |
| bash | `/etc/shells`, `/bin/bash`, `/usr/bin/bash`, `/usr/local/bin/bash`, Homebrew `/opt/homebrew/bin/bash` | `bash -l` on macOS, `bash` on Linux (configurable) |
| zsh | `/etc/shells`, `/bin/zsh`, `/usr/bin/zsh`, Homebrew paths | `zsh -l` on macOS |
| fish | `/etc/shells`, `/usr/bin/fish`, `/usr/local/bin/fish`, `/opt/homebrew/bin/fish` | `fish -l` |
| Default profile | `profiles.default` if set; otherwise the user's login shell | |

Only shells that exist and are executable are listed. Duplicates by resolved real path are merged.

### 6.4 Custom profiles

- Users add profiles in settings or by editing the settings file: any executable with args, cwd, env, name, icon and colour.
- A custom profile with the same `id` as a detected one overrides its fields.
- Validation: `command` must be a non-empty string; `args` an array of strings; `env` string-to-string; unknown fields rejected with a warning. Existence of the executable is checked at spawn, not at load, so profiles on removable drives do not disappear.
- Custom profiles are never executed just because they were detected or loaded; they run only when the user opens them.

### 6.5 Profile tests

- Unit tests with a fake filesystem and fake command runner for each detection rule, including UTF-16LE WSL output samples (with BOM, without BOM, error text).
- Integration: on each CI OS, list profiles and assert the expected defaults exist (Windows: Windows PowerShell and cmd; Linux: bash; macOS: zsh).

---

## 7. Copy and paste

### 7.1 Copy

- Copy the current selection as plain text. Wrapped lines are joined back into one line. Trailing spaces on each line are trimmed (setting `clipboard.trimTrailingSpaces`, default true).
- `clipboard.copyOnSelect` (default false): copy automatically when a selection finishes. Common on Linux; off elsewhere.
- If nothing is selected, copy shortcuts do nothing and are **not** sent to the shell, except Ctrl+C rules below.
- "Copy as HTML" is out of scope.

### 7.2 Copy/paste keys and Ctrl+C behaviour

| OS | Copy | Paste | Ctrl+C |
|---|---|---|---|
| Windows | Ctrl+Shift+C; Ctrl+C copies **only if there is a selection**, otherwise sends interrupt (Windows Terminal behaviour; setting `clipboard.ctrlCCopiesSelection`, default true) | Ctrl+Shift+V; Ctrl+V; Shift+Insert | interrupt when no selection |
| Linux | Ctrl+Shift+C | Ctrl+Shift+V; Shift+Insert | always interrupt |
| macOS | Cmd+C | Cmd+V | Ctrl+C always interrupt |

Right-click: setting `clipboard.rightClick` = `menu` (default: context menu with Copy, Paste, Select all, Clear), `paste`, or `none`. On Linux, middle-click pastes the primary selection when `clipboard.middleClickPaste` is true (default true on Linux).

### 7.3 Bracketed paste

- Use xterm.js `terminal.paste(text)`, which wraps the text in `ESC[200~` … `ESC[201~` when the application enabled bracketed paste mode (DECSET 2004), and converts newlines to carriage returns otherwise.
- Strip any `ESC[201~` sequences contained in the pasted text, so pasted content cannot end bracketed paste early and inject commands. xterm.js handles part of this; add a test.

### 7.4 Paste warnings

Show a confirmation dialog before pasting when **any** of these holds and the corresponding setting is on:
1. **Multi-line paste while bracketed paste is off:** the text has more than one line (after trimming one trailing newline) and the shell is not in bracketed paste mode. Each newline would run as Enter. Default on.
2. **Large paste:** more than 8 KiB or more than 20 lines (settings). Default on.
3. **Control characters:** the text contains C0 control characters other than tab and newline (for example ESC, `0x03`), or hidden Unicode direction controls (U+202A–U+202E, U+2066–U+2069). Default on.

The dialog shows a preview (first 10 lines, control characters shown visibly), the line count, and buttons **Paste**, **Paste as one line** (replace newlines with spaces), and **Cancel**. Escape cancels. The dialog is plain HTML/CSS with a CSS fade.

When bracketed paste is on, multi-line pastes go straight through, because the shell receives them as text and does not execute them until Enter. Large-paste and control-character warnings still apply.

### 7.5 Clipboard access

- Read and write the clipboard through the Tauri clipboard plugin or the webview clipboard API. **Assumption:** webview clipboard reads may require permission prompts or be blocked (especially WebKitGTK); prefer the native plugin for reads.
- Never log clipboard contents.
- OSC 52 (programs writing to the clipboard) is **disabled by default**; `clipboard.osc52Write` can enable it. OSC 52 reads (programs reading the clipboard) are always refused.

### 7.6 Clipboard tests

- Unit: newline normalization, warning decision table (multi-line × bracketed × size × control chars), stripping of `ESC[201~`, trailing-space trim.
- Integration/manual: paste into pwsh with PSReadLine (bracketed paste on), into cmd (off), into bash and zsh (on by default in recent versions), into vim insert mode.

---

## 8. Search in scrollback

- `@xterm/addon-search` on the focused pane.
- Open with the search keybinding (`Ctrl+Shift+F` / `Cmd+F`); a small search bar appears at the top right of the pane (CSS opacity/transform transition).
- Features: incremental search as you type; **Enter** = next match, **Shift+Enter** = previous match (aliases: F3 / Shift+F3); match case toggle; whole word toggle; regex toggle; match count and current index ("3/17"); highlight all matches with theme colours (`searchMatch`, `searchMatchActive`).
- Search covers scrollback plus the visible screen, including the alternate screen while it is active.
- **Escape** closes the bar, clears decorations and returns focus to the pane.
- Search state is per pane and remembered while the pane lives.
- Limits: regex errors show an inline message and do not throw. Very large scrollbacks must not freeze typing; cap highlight decorations (addon option).
- Tests: unit tests for the search bar state; fixture test that writes known lines and asserts match counts through the addon API.

---

## 9. Settings

### 9.1 Format and location (PM decision: JSONC)

- One **JSONC** file, `settings.json`, UTF-8, pretty-printed. Comments (`//`, `/* */`) are allowed for humans editing the file. The app strips comments on parse. **Settings UI writes must preserve comments and formatting** using a JSONC-aware edit (`jsonc-parser` `modify` / `applyEdits` on the frontend; never `JSON.stringify` of the whole document). A JSON Schema (`spec/settings-1.schema.json`) supports editor autocomplete.
- Location, using the OS config directory:

| OS | Path |
|---|---|
| Windows | `%APPDATA%\\RXTerm\\settings.json` |
| Linux | `$XDG_CONFIG_HOME/rxterm/settings.json`, default `~/.config/rxterm/settings.json` |
| macOS | `~/Library/Application Support/RXTerm/settings.json` |

- Data (database, recordings, exports) stays in the plan-final data directories: `%LOCALAPPDATA%\\RXTerm\\v2`, `~/.local/share/rxterm/`, `~/Library/Application Support/RXTerm/`. Settings are separate from data on Windows and Linux.
- A portable mode (`--settings <path>` or `RXTERM_SETTINGS`) is optional.
- Themes live in a `themes/` folder next to `settings.json`.

### 9.2 Schema (version 1)

```jsonc
{
  "schemaVersion": 1,
  "profiles": { "default": null, "list": [], "hiddenDetected": [] },
  "terminal": {
    "scrollback": 10000,
    "term": "xterm-256color",
    "cursorStyle": "block",          // block | underline | bar
    "cursorBlink": false,
    "exitBehavior": "keepOpen",      // keepOpen | closeOnSuccess | close
    "confirmCloseRunning": true,
    "splitInheritsCwd": true,
    "bell": "none",                  // none | visual
    "macOptionIsMeta": false
  },
  "font": {
    "family": "JetBrains Mono",
    "size": 14,
    "lineHeight": 1.1,
    "weight": 400,
    "weightBold": 700,
    "letterSpacing": 0,
    "ligatures": false
  },
  "rendering": { "renderer": "auto" }, // auto | webgl | dom
  "appearance": {
    "theme": "system",               // system (follow-OS, default) | dark | light | theme id
    "opacity": 1.0,
    "padding": 8,
    "tabBarPosition": "top",
    "reduceMotion": "system"         // system | always | never
  },
  "clipboard": {
    "copyOnSelect": false,
    "ctrlCCopiesSelection": true,
    "rightClick": "menu",
    "middleClickPaste": "auto",      // auto = true on Linux
    "trimTrailingSpaces": true,
    "warnMultilinePaste": true,
    "warnLargePasteBytes": 8192,
    "warnLargePasteLines": 20,
    "warnControlChars": true,
    "osc52Write": false
  },
  "tabs": { "maxTabs": 32 },
  "splits": { "maxPanesPerTab": 16 },
  // T23: Windows Terminal–style array (not a map). Later entries win on conflict.
  // QA remap tests append { keys, command, args? }. See spec/settings-1.schema.json.
  "keybindings": [
    // { "keys": "ctrl+shift+f", "command": "search" },
    // { "keys": ["ctrl+alt+left"], "command": "focusLeft" }
  ],
  "session": { "restoreLayout": false } // ignored until M2
}
```

**`keybindings` shape (T23):** an **array** of `{ "keys": string | string[], "command": string, "args"?: object }`. Do not use a `{ action: chord }` map — the Frontxie remap suite expects WT-style entries. Defaults live in code (`keybindings/defaults.ts`); the settings array holds overrides only.

A JSON Schema file `spec/settings-1.schema.json` is checked in the frontend tests and published for editors (Rust `schemars` generation may follow in T21).

### 9.3 Validation

- Parse errors: keep the last good settings in memory, show a non-blocking banner with file, line and column, and do not overwrite the file.
- Unknown keys: warn and ignore.
- Wrong types or out-of-range values: replace that key with its default and list it in the banner. Ranges: `font.size` 6–72, `scrollback` 0–1,000,000, `opacity` 0.2–1.0, `lineHeight` 0.8–3.0.
- Invalid keybinding chords: ignore that entry, keep the default, and report it.
- Missing file: create it with defaults on first launch.
- `schemaVersion` newer than the app supports: load known keys, warn, and never rewrite the file automatically.
- Older `schemaVersion`: migrate in memory and write the upgraded file on the next save, keeping a `.bak` copy.

### 9.4 Hot reload

- Watch the settings file and the themes folder with the `notify` crate. Debounce events by about 150 ms. Editors that save by rename-and-replace must be detected (watch the directory, not only the file).
- On change: reload, validate, and emit `settings_changed` to the UI with the full effective settings.
- Apply live where possible: font, theme, cursor, scrollback, keybindings, clipboard options, renderer. Profile changes affect new sessions only.
- Writes from the settings UI are atomic (write temp file, then rename) and mark the write so the watcher does not re-apply it twice.
- "Open settings file" command opens the file in the OS default editor.

### 9.5 Settings UI

- A settings view (Ctrl+, / Cmd+,) with sections for appearance, font, terminal, profiles, clipboard, keybindings and advanced (open JSONC).
- Every UI change writes to the same file, so the file stays the single source of truth.
- The command palette lists actions and profiles.

### 9.6 Settings tests

- Unit: defaults, validation table, migrations, override merging, keybinding parsing, JSONC comment stripping, **JSONC-preserving UI edits** (`setJsoncPath` keeps `//` and `/* */` comments).
- Integration: write the file externally and assert the UI receives `settings_changed` within 1 s on each OS; corrupt the file and assert the last good settings stay active.

---

## 10. Themes

### 10.1 Format

JSON files in the themes folder, or built in. Terminal colours map to xterm.js `ITheme`; UI colours map to CSS custom properties.

```json
{
  "schemaVersion": 1,
  "id": "rx-dark",
  "name": "RX Dark",
  "type": "dark",
  "terminal": {
    "background": "#0b0d10",
    "foreground": "#e6edf3",
    "cursor": "#e6edf3",
    "cursorAccent": "#0b0d10",
    "selectionBackground": "#264f78",
    "black": "#0b0d10", "red": "#ff4c60", "green": "#00d18f", "yellow": "#f0a500",
    "blue": "#3b82f6", "magenta": "#a855f7", "cyan": "#00d4ff", "white": "#d0d7de",
    "brightBlack": "#4a5568", "brightRed": "#ff7b8a", "brightGreen": "#4dffb8", "brightYellow": "#ffd166",
    "brightBlue": "#7aa7ff", "brightMagenta": "#c99bff", "brightCyan": "#7fe7ff", "brightWhite": "#ffffff",
    "searchMatch": "#f0a50066",
    "searchMatchActive": "#00d4ffaa"
  },
  "ui": {
    "bgDeep": "#050607",
    "bgPanel": "#101214",
    "border": "#1a1e22",
    "text": "#e6edf3",
    "textDim": "#8b949e",
    "accent": "#00d4ff",
    "danger": "#ff4c60"
  }
}
```

Validation: colours are `#rgb`, `#rrggbb` or `#rrggbbaa`; missing colours fall back to the `rx-dark` values with a warning.

### 10.2 Built-in themes

- User-facing modes (PM decision): **`dark`**, **`light`**, **`system`** (follow-OS). Default is **`system`**.
- Built-in palettes: `rx-dark` (used when mode is `dark`, or when `system` resolves to dark), `rx-light` (used when mode is `light`, or when `system` resolves to light).
- V1 themes: `hacker`, `matrix`, `ember`, `arctic`, `violet`. Port their palettes from V1 CSS where they can be read. Keeping V1's "hacker" theme remains optional until a separate product decision; include them as optional built-ins for now.
- Familiar palettes for comparison: `campbell` (Windows Terminal default), `solarized-dark`, `solarized-light`. Check licences before bundling.

### 10.3 Applying themes and CSS-only transitions

- The theme engine sets CSS custom properties on `:root` (and `color-scheme`) and calls `terminal.options.theme = ...` for each pane.
- Theme changes animate with a CSS transition on UI colours (background, border, text) of 150–200 ms. Terminal cell colours change immediately, because xterm.js draws them on canvas/WebGL and CSS cannot transition them. Do not animate terminal content.
- `prefers-reduced-motion: reduce` or `appearance.reduceMotion: always` disables transitions.
- When `appearance.theme` is `system` (default), follow `prefers-color-scheme` and update live when the OS scheme changes.
- No GSAP, Anime.js, Barba.js or Motion. CI checks the lockfiles.

### 10.4 Theme tests

- Unit: validation, fallback, mapping to xterm theme and CSS variables.
- Visual/manual: switch themes in each renderer (WebGL, DOM) and confirm colours, selection and search highlights update.

---

## 11. VT conformance test fixtures

### 11.1 Layers

1. **Recorded escape-sequence fixtures (primary, runs in CI on all OSes).**
   - Each fixture is a pair: `fixtures/vt/<name>.in` (raw bytes, binary-safe) and `fixtures/vt/<name>.grid.json` (expected screen: lines of cells with character, width, foreground, background and attributes; cursor position; modes such as alternate screen, bracketed paste, application cursor keys; scrollback lines where relevant).
   - A Node test runner loads `@xterm/headless` with the same options and addons as the app, writes the input, waits for the write callback, and serializes the buffer into the grid format for comparison.
   - Fixtures are grouped by feature: printing and wrapping; cursor movement (CUU/CUD/CUF/CUB/CUP/HVP); erase (ED/EL/ECH); insert/delete lines and chars (IL/DL/ICH/DCH); scroll regions (DECSTBM, SU/SD); SGR (16 colours, 256 colours, truecolor, bold, faint, italic, underline styles, inverse, hidden, strikethrough); alternate screen (1049/1047/47) and restore; save/restore cursor; tab stops; origin mode; autowrap and delayed wrap; wide characters, combining marks, emoji ZWJ sequences; OSC 0/2 titles; OSC 8 hyperlinks; bracketed paste mode; mouse modes; device status and attribute replies (the reply bytes sent back are captured and compared); resize and reflow.
2. **Recorded real-program sessions.** Capture raw output from real programs with a recorder script: pwsh prompt and PSReadLine editing, cmd `dir`, bash and zsh prompts, `vim` opening and quitting, `htop`/`top`, `less`, `tmux` (Linux/macOS), a progress bar, and a resize mid-stream. Store input plus resize events with offsets, and the expected final grid. Include ConPTY captures from Windows, because ConPTY output differs from native VT output.
3. **esctest (secondary, scheduled or manual).** esctest/esctest2 (Thomas Dickey) drives a terminal and checks replies. Proposal: nightly/manual until stable; not a PR gate initially.
4. **vttest (manual).** Interactive checklist with screenshots before M1 closes.

### 11.2 Golden updates

- Grid goldens are updated only with `--update-goldens` locally, and the diff is reviewed in the PR.
- A fixture that documents a known xterm.js limitation is marked `known_issue` with a link, and reported separately rather than silently skipped.

### 11.3 CI

- The fixture runner is a Vitest (or Node test) job in the frontend pipeline and runs on windows-latest, ubuntu-latest and macos-latest.
- Rust PTY integration tests run real shells per OS (§3.10).
- Failures upload the actual grid and a text diff as CI artifacts.

---

## 12. Latency and performance targets

Targets come from plan-final §4 and plan-maxxie §3.4. Numbers marked "proposed" are added by this spec.

| Metric | Target | How measured |
|---|---|---|
| Cold start to first prompt | under 800 ms | From process start to first PTY output rendered; median of 10 cold starts. |
| Warm start to prompt | under 500 ms (proposed) | Same, repeated launches. |
| Keystroke-to-glyph latency | p95 under 30 ms | Software timestamps + optional high-speed camera / typometer; 200 samples per shell. |
| Throughput | `cat` of 100 MB ≤ 1.5× Windows Terminal (Windows); compare GNOME/Terminal.app on Unix (proposed) | Fixed ASCII and coloured/Unicode files; best of 3; record renderer. |
| Output flood responsiveness | UI responsive during `yes` 30 s; Ctrl+C stops within 500 ms (proposed) | Automated script. |
| Idle memory, one tab | under 200 MB total | Sum of app + webview private working set / RSS after 60 s idle. |
| Memory per extra tab | under 40 MB (proposed) | (10 tabs − 1 tab) / 9. |
| Memory after flood | within 20% of idle after 100 MB cat + 60 s idle (proposed) | Same method. |
| 10 tabs stability | 10 tabs, 1 hour, no crash, memory growth under 10% after warm-up (proposed) | Scripted. |
| Resize | final layout within 100 ms after drag ends (proposed) | Timestamp resize → frame. |

Rules:
- Benchmarks for release comparisons use a fixed reference machine; CI micro-benchmarks fail only on large regressions (~25%) until baselines stabilize.
- Record results in `bench/results/<date>-<os>-<commit>.json`.
- If WebGL in the webview misses targets, the renderer can be swapped without touching recording or learning (plan-final).

---

## 13. Acceptance tests per OS

Each step is checkable. Record evidence (screenshots, logs, benchmark JSON). Steps marked (manual) need a person or a desktop session.

### 13.1 Common steps (run on Windows, Linux and macOS)

| # | Step | Expected result |
|---|---|---|
| C1 | Launch the app. | Window opens with one tab running the default profile and a prompt. No network requests for fonts. |
| C2 | Type `echo hello` and Enter. | `hello` appears once, prompt returns. |
| C3 | Run a full-screen app: `vim` (or `nano`), edit, resize, quit; also `top`/`htop`. | Screen draws and resizes correctly; previous screen restored on exit. |
| C4 | Print Unicode sample. | Correct widths; emoji/combining marks not split. |
| C5 | Print 16 / 256 / truecolor samples. | Colours match theme. |
| C6 | Resize window repeatedly. | Final screen correct; no crash. |
| C7 | Open 5 tabs (Ctrl+Shift+T / Cmd+T). Switch, reorder, rename. | Correct behaviour. |
| C8 | Nested splits, focus, resize, zoom. | Nested splits and zoom work. |
| C9 | Close panes until last, then close. | Collapse and focus rules hold. |
| C10 | `exit` with code 0 and `exitBehavior: keepOpen` (default). | Pane stays; shows exit code 0 and restart/close hint. |
| C11 | `exit 3` with `keepOpen` or `closeOnSuccess`. | Pane stays; shows exit code 3; Enter restarts; close chord closes. |
| C11b | `exit` with code 0 and `exitBehavior: closeOnSuccess`. | Pane auto-closes (tab closes if last pane). |
| C11c | `exit 3` with `exitBehavior: close`. | Pane auto-closes regardless of code. |
| C12 | Select, copy, paste into another app. | Clipboard correct; wrapped lines joined. |
| C13 | Paste a single line. | Appears; not executed. |
| C14 | Paste three lines without bracketed paste. | Warning dialog; Cancel / one-line / Paste work. |
| C15 | Paste three lines with bracketed paste on. | No multi-line warning; not executed until Enter. |
| C16 | Paste text containing ESC or Ctrl+C. | Control-character warning. |
| C17 | Search scrollback. | Counts/highlights correct; Escape restores focus. |
| C18 | Ctrl+click / Cmd+click `https://` URL. | Opens in browser; `file:` / `javascript:` refused. |
| C19 | Edit settings.json externally (font/theme). | Applies within 1 s. |
| C20 | Invalid JSONC in settings.json. | Banner with location; last good settings kept. |
| C21 | Out-of-range value (`"font.size": 500`). | Default used; banner lists key. |
| C22 | Switch built-in themes. | Colours update; reduced motion disables transition. |
| C23 | Force `dom` / `webgl`. | Each draws; diagnostics show renderer. |
| C24 | Simulate WebGL context loss (manual / `__RXTERM_TEST__`). | Falls back to DOM; content kept. |
| C25 | Enable ligatures with Fira Code. | Ligatures via DOM renderer; note shown. |
| C26 | Start missing-executable profile. | Inline error; other panes fine. |
| C27 | 10 tabs, 1 hour. | No crash; memory within §12. |
| C28 | Quit with running long command. | No orphan descendants. |
| C29 | Banned deps check. | No gsap / animejs / @barba/core / motion / framer-motion. |
| C30 | VT fixtures + PTY integration. | Pass or listed known issues. |
| C31 | Benchmarks. | Recorded with renderer and hardware. |

### 13.2 Windows-specific steps

| # | Step | Expected result |
|---|---|---|
| W1 | List profiles. | pwsh (if installed), Windows PowerShell, cmd, WSL distros (clean names), Git Bash (if installed). |
| W2 | Open each profile; simple command. | Starts; expected output. |
| W3 | WSL `vim` / `htop`, resize. | Correct. |
| W4 | Git Bash `vim`, arrows, Home/End, Tab. | Keys work. |
| W5 | Ctrl+C with/without selection in pwsh. | Interrupt vs copy. |
| W6 | Resize in Windows PowerShell 5.1 and pwsh. | Final screen correct. |
| W7 | Large output + Ctrl+C. | Streams; stops promptly. |
| W8 | Close tab with process tree. | Children gone. |
| W9 | Close app with open WSL. | Exits within timeout; no orphan RXTerm. |
| W10 | WSL default. | Starts in Linux home. |
| W11 | Non-ASCII paths/text. | Displayed correctly. |
| W12 | Windows 10 1809+ if available: C10 and C28. | Shutdown does not hang. |

### 13.3 Linux-specific steps

| # | Step | Expected result |
|---|---|---|
| L1–L10 | As in Maxxie draft: profiles, vim/htop/tmux, `stty size`, middle-click paste, Ctrl+C vs Ctrl+Shift+C, locale, cwd inheritance, kill -9, X11/Wayland. | As specified in draft acceptance. |

### 13.4 macOS-specific steps

| # | Step | Expected result |
|---|---|---|
| M1–M10 | As in Maxxie draft: zsh login shell, Cmd chords, Option/meta, IME, vim/tmux, Retina, cwd inheritance, settings path. | As specified in draft acceptance. |

---

## 14. Task breakdown for a Cursor cloud agent

**Before starting any task:** history rewrite is done; work on short-lived branches (`cursor/m1-*-df19`). Use **Auto mode only**. Author commits as `RANJITH12022004 <122893092+RANJITH12022004@users.noreply.github.com>` with no co-author trailers. Each task is one PR-sized change with tests into `v2`. Do not merge without Ranjith. Do not start a task until its dependencies are merged or available on the working branch.

Paths follow §2.2 mapping onto the M0 layout.

### Phase A: foundations for M1

**T01. M1 ADR and dependency check**
- Files: `docs/adr/m1-*.md`, `apps/desktop/package.json`, workspace `Cargo.toml`.
- Work: record decisions: xterm.js version, renderer fallback order, IPC transport, settings format (**JSONC**) and paths, ligature approach, ConPTY source (**bundled NuGet sideload + system fallback**), Windows minimum 1809, keybinding style, session restore deferred. Add `portable-pty` 0.9, `@xterm/*` packages. Confirm no GSAP/Anime/Barba/Motion.
- Done: ADRs committed; project builds on all three OSes.
- Tests: CI green; dependency ban check passes.

**T02. `rx-pty` crate skeleton and trait**
- Files: `crates/rx-pty/{Cargo.toml,src/lib.rs,src/session.rs,src/error.rs}`, workspace `Cargo.toml`.
- Work: `PtySession` trait, `TermSize`, error types, fake PTY for tests.
- Done: crate compiles on all OSes; fake PTY usable in tests.
- Tests: unit tests for size clamping and error mapping.

### Phase B: PTY

**T03. Spawn, env and cwd** — as Maxxie draft.
**T04. Reader, writer, exit and shutdown** — include ConPTY drain + close-on-separate-thread (**required**).
**T05. Session manager and IPC commands** — as Maxxie draft.
**T06. Output batching and backpressure** — as Maxxie draft.

### Phase C: rendering

**T07–T10** — Terminal pane, renderer fallback, fonts/zoom/ligatures (off by default), resize — as Maxxie draft.

### Phase D: profiles

**T11–T13** — Windows / Unix detection, picker UI — as Maxxie draft.

### Phase E: layout

**T14–T16** — Split model, tabs/splits UI, keybinding dispatcher with **§5.2 PM defaults** (plain Ctrl+W/T reach shell) — as Maxxie draft with that binding rule.

### Phase F: clipboard, search, links

**T17–T20** — as Maxxie draft.

### Phase G: settings and themes

**T21–T24** — settings store uses **JSONC** + schema; hot reload; settings UI; themes — as Maxxie draft with JSONC. **T23 keybindings** are a WT-style **array** of `{ keys, command, args? }` (`spec/settings-1.schema.json`).

### Phase H: conformance, performance, acceptance

**T25–T30** — VT fixtures, PTY CI suite, benchmarks, banned-deps + commit-author checks, e2e smoke, acceptance evidence — as Maxxie draft.

Dependency order: T01 → T02 → T03 → T04 → T05 → T06 → T07 → (T08, T09, T10) → (T11 → T12 → T13) → (T14 → T15 → T16) → (T17 → T18, T19, T20) → (T21 → T22 → T23, T24) → (T25, T26, T27, T28, T29) → T30.

### 14.1 CI matrix (GitHub Actions)

Prefer the one-job-per-OS CI pattern already used on `v2` feature branches (avoids macOS runner queue cancels). Matrix OSes: `windows-latest`, `ubuntu-latest`, `macos-latest`.

Jobs/steps: `cargo fmt --check`, `clippy -D warnings`, `cargo test --workspace`, frontend lint/typecheck/tests, VT fixtures when present, banned animation deps, commit author/trailer check, Tauri build, e2e where supported, benchmarks informational on `main`.

Notes:
- Ubuntu needs WebKitGTK / Tauri Linux deps.
- WSL on GitHub-hosted Windows is assumed unavailable; WSL acceptance is manual.
- Windows 10 1809 coverage for ConPTY close may be manual (hosted images are Server SKUs).
- CI must not push to the repo.

---

## 15. Risks and open questions

### 15.1 Risks

| Risk | Impact | Mitigation |
|---|---|---|
| ConPTY redraws and resize repaints | Flicker, fixture noise | Accept cosmetic flicker if final screen correct; keep raw bytes + resize log |
| `ClosePseudoConsole` deadlock on older Windows | Hang on close | Drain output; close from non-reader thread; test shutdown |
| Orphan child processes on Windows | Leftover helpers | Job Object / process-tree kill; W8 |
| WebView slower than native terminals | Missed targets | Measure early; swappable renderer |
| WebGL context limits | Drop to slower renderer | Release hidden-tab contexts |
| IPC overhead | Throughput loss | Binary channel; batch; measure |
| Clipboard restrictions in webview | Paste fails | Native plugin; per-OS tests |
| Ligatures vs WebGL | Expectation mismatch | DOM when ligatures on; document |
| WSL detection slow/absent | Delay / missing profiles | Background detection + timeout |
| Git Bash under ConPTY | Broken keys | W4 |
| Scope creep | Slip | Keep M2+ out of M1; **no session restore in M1** |

### 15.2 Open questions — resolved by PM

| # | Question | Decision |
|---|---|---|
| 1 | Keybindings WT-style vs V1 Ctrl+T/W? | **WT-style**; plain Ctrl+W/T reach shell; Cmd+T/W on macOS |
| 2 | Keep V1 themes as built-ins? | Still open for product; optional built-ins OK for now |
| 3 | Session restore in M1? | **No — M2** |
| 4 | Minimum Windows? | **1809 (17763)**; primary Windows 11 |
| 5 | Exit behaviour default? | **`keepOpen`** (`terminal.exitBehavior`: keepOpen \| closeOnSuccess \| close) |
| 6 | Plain JSON vs comments? | **JSONC** + JSON Schema; UI saves preserve comments via `jsonc-parser` |
| 7 | Repo layout after rewrite? | **Keep M0 layout**; map §2.1 → §2.2 |
| 8 | ConPTY bundle? | **Yes** — NuGet `Microsoft.Windows.Console.ConPTY` **1.25.261218001**, SHA-256 verify, sideload, system fallback + log |
| 9–12 | portable-pty / canvas addon / xterm pin / WSL in CI | portable-pty 0.9; **no canvas**; xterm 5.5; WSL CI assumed skip |
| 13 | Last tab closes window? | **Yes** |
| 14 | Duplicate pane names scope? | **Per window** |
| 15 | WSL pane shell label? | **Distro name** (e.g. `Ubuntu · api`) |
| 16 | Pane focus chord? | **Ctrl+Alt+Arrow** (Win/Linux); plain Alt+Arrow → PTY |

### 15.3 Assumptions made in this spec

- M1 must build and pass automated tests on all three OSes; polish in M9.
- M0 layout is used (§2.2).
- `portable-pty` 0.9 details beyond docs.rs need verification at implementation time.
- Windows Job Object for process-tree kill.
- No canvas addon (WebGL → DOM only); unicode11 in M1, graphemes optional later.
- `windowsPty` option availability.
- Browser WebGL context limits.
- GitHub-hosted Windows runners lack a usable WSL distro.
- Settings are **JSONC** (PM).
- Proposed performance numbers not in plan-final remain marked "proposed".

---

## 16. M1 exit checklist

- [ ] All tasks T01–T30 merged through PRs with green CI on windows-latest, ubuntu-latest and macos-latest.
- [ ] PowerShell, cmd and WSL work, including full-screen apps, Unicode and emoji (plan-final M1 AC).
- [ ] Git Bash on Windows and bash, zsh, fish on Linux/macOS work.
- [ ] VT fixtures pass; manual vttest checklist done with screenshots.
- [ ] 10 tabs stable for 1 hour.
- [ ] Startup, keystroke-to-glyph, throughput and memory measured and recorded.
- [ ] No GSAP, Anime.js, Barba.js or Motion in the dependency tree.
- [ ] Every commit authored as `RANJITH12022004 <122893092+RANJITH12022004@users.noreply.github.com>`, with no co-author lines.
- [ ] All agent work ran in Cursor Auto mode only.
- [ ] Evidence attached and reported to Roxxie.
- [ ] Session restore explicitly deferred to M2 (not claimed done).
