# VT fixtures

Each case is three files with the same `<name>`:

| File | Content |
|---|---|
| `<name>.in` | Raw input bytes as a PTY would deliver them (binary safe, may contain invalid UTF-8). |
| `<name>.case.json` | Metadata: `description`, `cols`, `rows`, optional `chunks` (feed sizes, cycled), `check_byte_by_byte` (default true), optional `resizes` (`[{at_offset, cols, rows}]`), optional `known_issue`. |
| `<name>.grid.json` | Golden screen state (see below). |

## Golden format (`rxterm-vt-grid/1`, informal)

```json
{
  "cols": 20, "rows": 6,
  "cursor": { "row": 2, "col": 0, "visible": true },
  "modes": { "alt_screen": false, "autowrap": true, "bracketed_paste": false, "app_cursor_keys": false },
  "title": "optional window title",
  "lines": ["visible row text, trailing blanks trimmed"],
  "attrs": [ { "row": 0, "col": 0, "len": 4, "fg": "1" } ],
  "osc_events": [ { "offset": 0, "kind": "osc133", "payload": "133;A", "terminator": "bel" } ],
  "replies_hex": "1b5b323b3352"
}
```

- `attrs` lists runs of cells whose attributes differ from the default. Flags: `bold`, `faint`, `italic`, `underline`, `inverse`, `hidden`, `strike`. Colours: `"1"`..`"15"` palette, `"i<n>"` 256-colour index, `"#rrggbb"` truecolor.
- `osc_events` records OSC sequences in stream order. `kind` is `osc133`, `osc633`, `osc7`, `title` or `other`. `terminator` is `bel`, `st`, `aborted` (CAN, SUB or a bare ESC) or `none` (unterminated at end of input). An OSC payload over **64 KiB** is **discarded whole** (never truncated or forwarded); implementations bump a counter and emit a debug log. `oversize: true` on an event means the sequence was discarded for that reason (no partial payload).
- `replies_hex` is the bytes the terminal sends back (DSR/DA), if any.

## Running

```bash
cargo test -p rx-vt --test vt_fixtures
cargo test -p rx-vt --test vt_chunk_proptest
```

**Source of truth:** Rust `rx-vt` (product headless model when present; until M2, the QA reference model in `crates/rx-vt/tests/support/vtref.rs` for the documented subset). `@xterm/headless` is a **separate cross-check** (`npm run vt:xterm-crosscheck` / CI job `vt-xterm-crosscheck`), not the golden generator.

## Updating goldens

```bash
UPDATE_GOLDENS=1 cargo test -p rx-vt --test vt_fixtures
git diff fixtures/vt
```

Review every changed golden before committing. Mark a fixture that documents a known limitation with `"known_issue": "..."` in its `.case.json`.

## Seed cases

plain_text, crlf_wrap, wrap_exact_margin, sgr_colors, cursor_movement, erase_insert_delete, scroll_region, alt_screen, alt_screen_active, save_restore_cursor, tabs_backspace, osc_title, osc133_abcd_bel, osc133_abcd_st, osc133_split_chunks, osc133_split_3, osc133_exit_malformed, osc_unterminated_eof, osc_aborted_by_esc, osc_aborted_by_can, osc7_cwd_bel, osc7_cwd_st_windows, osc7_split_st, osc_oversize, osc633_vscode, utf8_split_chunks, wide_chars, wide_char_at_margin, dsr_reply, progress_redraw.
