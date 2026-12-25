//! Minimal reference VT model used as the oracle for fixtures/vt goldens.
//!
//! QA scaffolding, not product code. It implements a small, documented subset of
//! VT behaviour so the fixture goldens can be generated and checked before the
//! headless VT (rx-vt / rx-vt-api VtView, M2) exists. When the real model lands,
//! the fixture tests compare its snapshot with the same goldens
//! (see tests/vt_fixtures.rs).
//!
//! Supported:
//! - printable text (UTF-8, including sequences split across feed calls; wide
//!   chars take 2 cells; combining marks attach to the previous cell),
//!   autowrap with delayed wrap at the right margin
//! - C0: BEL (ignored), BS, HT (8-column tab stops), LF, VT, FF, CR
//! - CSI: CUU/CUD/CUF/CUB, CNL/CPL, CHA, CUP/HVP, ED (0/1/2), EL (0/1/2),
//!   ICH/DCH/ECH, IL/DL, SU/SD, SGR, DECSTBM, SCOSC/SCORC (s/u), DSR 6, DA
//! - ESC 7/8, ESC D/E/M, ESC c (RIS), charset designation ESC ( ) * + skipped
//! - private modes: ?25 cursor visibility, ?7 autowrap, ?1049/?1047/?47 alt
//!   screen, ?2004 bracketed paste, ?1 application cursor keys
//! - OSC (BEL or ST terminated): 0/2 title, 7 cwd, 133 and 633 shell
//!   integration. OSC never changes the grid. Other OSC numbers are "other".
//! - DCS/APC/PM/SOS strings are skipped until ST or BEL.
//!
//! Not supported (fixtures avoid them): scrollback, insert mode, origin mode,
//! reflow on resize.

#![allow(dead_code)]

use serde::{Deserialize, Serialize};

/// Maximum OSC payload bytes kept before the sequence is flagged oversize.
pub const OSC_MAX_PAYLOAD: usize = 64 * 1024;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Attrs {
    #[serde(default, skip_serializing_if = "is_false")]
    pub bold: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub faint: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub italic: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub underline: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub inverse: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub hidden: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub strike: bool,
    /// "1".."15" palette, "i<n>" 256-colour index, "#rrggbb" truecolor.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fg: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bg: Option<String>,
}

fn is_false(b: &bool) -> bool {
    !*b
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Cell {
    text: String,
    width: u8,
    attrs: Attrs,
}

impl Cell {
    fn blank(attrs: &Attrs) -> Self {
        // Erased cells keep the current background (BCE) but no other attrs.
        Cell {
            text: " ".into(),
            width: 1,
            attrs: Attrs {
                bg: attrs.bg.clone(),
                ..Attrs::default()
            },
        }
    }
}

/// One run of cells on a row that share non-default attributes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AttrRun {
    pub row: u16,
    pub col: u16,
    pub len: u16,
    #[serde(flatten)]
    pub attrs: Attrs,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CursorState {
    pub row: u16,
    pub col: u16,
    pub visible: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Modes {
    pub alt_screen: bool,
    pub autowrap: bool,
    pub bracketed_paste: bool,
    pub app_cursor_keys: bool,
}

/// OSC event observed in the stream.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OscEvent {
    /// Byte offset in the input stream where the OSC started (the ESC or 0x9D).
    pub offset: u64,
    /// "osc133", "osc633", "osc7", "title", or "other".
    pub kind: String,
    /// Payload after "OSC", lossily decoded (truncated if oversize).
    pub payload: String,
    /// "bel", "st", "aborted", or "none" (unterminated at end of input).
    pub terminator: String,
    /// Payload exceeded OSC_MAX_PAYLOAD.
    #[serde(default, skip_serializing_if = "is_false")]
    pub oversize: bool,
}

/// Golden screen state. Field order is the on-disk order.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GridSnapshot {
    pub cols: u16,
    pub rows: u16,
    pub cursor: CursorState,
    pub modes: Modes,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// Visible rows, trailing blanks trimmed.
    pub lines: Vec<String>,
    /// Attribute runs that differ from default.
    #[serde(default)]
    pub attrs: Vec<AttrRun>,
    /// OSC events in stream order.
    #[serde(default)]
    pub osc_events: Vec<OscEvent>,
    /// Reply bytes the terminal would send back (DSR/DA), hex encoded.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub replies_hex: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    Ground,
    Esc,
    EscCharset,
    Csi,
    Osc,
    OscEsc,
    Str,
    StrEsc,
}

#[derive(Clone, Debug)]
struct SavedCursor {
    row: usize,
    col: usize,
    attrs: Attrs,
}

pub struct RefVt {
    cols: usize,
    rows: usize,
    primary: Vec<Vec<Cell>>,
    alt: Vec<Vec<Cell>>,
    alt_active: bool,
    row: usize,
    col: usize,
    pending_wrap: bool,
    attrs: Attrs,
    saved: Option<SavedCursor>,
    scroll_top: usize,
    scroll_bottom: usize,
    cursor_visible: bool,
    autowrap: bool,
    bracketed_paste: bool,
    app_cursor_keys: bool,
    title: Option<String>,
    state: State,
    seq: Vec<u8>,
    seq_start: u64,
    osc_oversize: bool,
    pos: u64,
    utf8_pending: Vec<u8>,
    osc_events: Vec<OscEvent>,
    replies: Vec<u8>,
}

fn blank_line(cols: usize) -> Vec<Cell> {
    vec![
        Cell {
            text: " ".into(),
            width: 1,
            attrs: Attrs::default()
        };
        cols
    ]
}

fn utf8_len(b: u8) -> usize {
    if b < 0x80 {
        1
    } else if b >> 5 == 0b110 {
        2
    } else if b >> 4 == 0b1110 {
        3
    } else if b >> 3 == 0b11110 {
        4
    } else {
        1
    }
}

/// Display width: 0 for combining marks, 2 for common wide ranges, else 1.
pub fn char_width(ch: char) -> u8 {
    let c = ch as u32;
    let combining = matches!(c,
        0x0300..=0x036F | 0x1AB0..=0x1AFF | 0x1DC0..=0x1DFF | 0x20D0..=0x20FF | 0xFE20..=0xFE2F
        | 0xFE00..=0xFE0F | 0x200D);
    if combining {
        return 0;
    }
    let wide = matches!(c,
        0x1100..=0x115F | 0x2E80..=0x303E | 0x3041..=0x33FF | 0x3400..=0x4DBF | 0x4E00..=0x9FFF
        | 0xA000..=0xA4CF | 0xAC00..=0xD7A3 | 0xF900..=0xFAFF | 0xFE30..=0xFE4F
        | 0xFF00..=0xFF60 | 0xFFE0..=0xFFE6 | 0x1F300..=0x1F64F | 0x1F900..=0x1F9FF
        | 0x20000..=0x3FFFD);
    if wide {
        2
    } else {
        1
    }
}

impl RefVt {
    pub fn new(cols: u16, rows: u16) -> Self {
        let cols = cols.max(1) as usize;
        let rows = rows.max(1) as usize;
        RefVt {
            cols,
            rows,
            primary: vec![blank_line(cols); rows],
            alt: vec![blank_line(cols); rows],
            alt_active: false,
            row: 0,
            col: 0,
            pending_wrap: false,
            attrs: Attrs::default(),
            saved: None,
            scroll_top: 0,
            scroll_bottom: rows - 1,
            cursor_visible: true,
            autowrap: true,
            bracketed_paste: false,
            app_cursor_keys: false,
            title: None,
            state: State::Ground,
            seq: Vec::new(),
            seq_start: 0,
            osc_oversize: false,
            pos: 0,
            utf8_pending: Vec::new(),
            osc_events: Vec::new(),
            replies: Vec::new(),
        }
    }

    fn grid(&mut self) -> &mut Vec<Vec<Cell>> {
        if self.alt_active {
            &mut self.alt
        } else {
            &mut self.primary
        }
    }

    /// Feed bytes. May be called with any chunking; state carries across calls.
    pub fn feed(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.step(b);
        }
    }

    fn step(&mut self, b: u8) {
        let at = self.pos;
        self.pos += 1;
        if self.state == State::Ground && !self.utf8_pending.is_empty() {
            if b & 0xC0 == 0x80 {
                self.utf8_pending.push(b);
                let need = utf8_len(self.utf8_pending[0]);
                if self.utf8_pending.len() >= need {
                    let buf = std::mem::take(&mut self.utf8_pending);
                    match std::str::from_utf8(&buf) {
                        Ok(s) => {
                            for ch in s.chars() {
                                self.print(ch);
                            }
                        }
                        Err(_) => self.print('\u{FFFD}'),
                    }
                }
                return;
            }
            self.utf8_pending.clear();
            self.print('\u{FFFD}');
        }

        match self.state {
            State::Ground => {
                if b == 0x1b {
                    self.state = State::Esc;
                    self.seq.clear();
                    self.seq_start = at;
                } else if b == 0x9b {
                    self.state = State::Csi;
                    self.seq.clear();
                } else if b == 0x9d {
                    self.start_osc(at);
                } else if b < 0x20 || b == 0x7f {
                    self.exec_c0(b);
                } else if b < 0x80 {
                    self.print(b as char);
                } else if utf8_len(b) > 1 {
                    self.utf8_pending.push(b);
                } else {
                    self.print('\u{FFFD}');
                }
            }
            State::Esc => match b {
                b'[' => {
                    self.state = State::Csi;
                    self.seq.clear();
                }
                b']' => self.start_osc(self.seq_start),
                b'P' | b'X' | b'^' | b'_' => self.state = State::Str,
                b'(' | b')' | b'*' | b'+' => self.state = State::EscCharset,
                b'7' => {
                    self.save_cursor();
                    self.state = State::Ground;
                }
                b'8' => {
                    self.restore_cursor();
                    self.state = State::Ground;
                }
                b'D' => {
                    self.line_feed();
                    self.state = State::Ground;
                }
                b'E' => {
                    self.col = 0;
                    self.pending_wrap = false;
                    self.line_feed();
                    self.state = State::Ground;
                }
                b'M' => {
                    self.reverse_index();
                    self.state = State::Ground;
                }
                b'c' => {
                    let (c, r) = (self.cols as u16, self.rows as u16);
                    let events = std::mem::take(&mut self.osc_events);
                    let pos = self.pos;
                    *self = RefVt::new(c, r);
                    self.osc_events = events;
                    self.pos = pos;
                }
                0x1b => {}
                _ => self.state = State::Ground,
            },
            State::EscCharset => self.state = State::Ground,
            State::Csi => {
                if (0x40..=0x7e).contains(&b) {
                    let seq = std::mem::take(&mut self.seq);
                    self.exec_csi(&seq, b);
                    self.state = State::Ground;
                } else if b == 0x1b {
                    self.state = State::Esc;
                } else if b == 0x18 || b == 0x1a {
                    self.state = State::Ground;
                } else if b < 0x20 {
                    self.exec_c0(b);
                } else if self.seq.len() < 256 {
                    self.seq.push(b);
                }
            }
            State::Osc => match b {
                0x07 => self.finish_osc("bel"),
                0x1b => self.state = State::OscEsc,
                0x9c => self.finish_osc("st"),
                0x18 | 0x1a => self.abort_osc(),
                _ => self.push_osc(b),
            },
            State::OscEsc => {
                if b == b'\\' {
                    self.finish_osc("st");
                } else {
                    // Bare ESC aborts the OSC and starts a new escape sequence.
                    self.abort_osc();
                    self.state = State::Esc;
                    self.seq.clear();
                    self.seq_start = at;
                    self.pos -= 1;
                    self.step(b);
                }
            }
            State::Str => {
                if b == 0x1b {
                    self.state = State::StrEsc;
                } else if b == 0x07 || b == 0x9c {
                    self.state = State::Ground;
                }
            }
            State::StrEsc => {
                self.state = if b == b'\\' {
                    State::Ground
                } else {
                    State::Str
                };
            }
        }
    }

    /// Call at end of input: an unterminated OSC is reported with terminator "none".
    pub fn finish(&mut self) {
        if !self.utf8_pending.is_empty() {
            self.utf8_pending.clear();
            self.print('\u{FFFD}');
        }
    }

    fn start_osc(&mut self, at: u64) {
        self.state = State::Osc;
        self.seq.clear();
        self.seq_start = at;
        self.osc_oversize = false;
    }

    fn push_osc(&mut self, b: u8) {
        if self.seq.len() < OSC_MAX_PAYLOAD {
            self.seq.push(b);
        } else {
            self.osc_oversize = true;
        }
    }

    fn finish_osc(&mut self, term: &str) {
        let payload = String::from_utf8_lossy(&self.seq).into_owned();
        let oversize = self.osc_oversize;
        self.apply_osc(&payload);
        self.push_event(payload, term, oversize);
        self.state = State::Ground;
    }

    fn abort_osc(&mut self) {
        let payload = String::from_utf8_lossy(&self.seq).into_owned();
        let oversize = self.osc_oversize;
        self.push_event(payload, "aborted", oversize);
        self.state = State::Ground;
    }

    fn push_event(&mut self, payload: String, term: &str, oversize: bool) {
        let kind = osc_kind(&payload);
        self.osc_events.push(OscEvent {
            offset: self.seq_start,
            kind: kind.into(),
            payload,
            terminator: term.into(),
            oversize,
        });
        self.seq.clear();
    }

    fn apply_osc(&mut self, payload: &str) {
        if let Some(t) = payload
            .strip_prefix("0;")
            .or_else(|| payload.strip_prefix("2;"))
        {
            self.title = Some(t.to_string());
        }
    }

    fn exec_c0(&mut self, b: u8) {
        match b {
            0x08 => {
                if self.pending_wrap {
                    self.pending_wrap = false;
                } else if self.col > 0 {
                    self.col -= 1;
                }
            }
            0x09 => {
                let next = ((self.col / 8) + 1) * 8;
                self.col = next.min(self.cols - 1);
                self.pending_wrap = false;
            }
            0x0a..=0x0c => self.line_feed(),
            0x0d => {
                self.col = 0;
                self.pending_wrap = false;
            }
            _ => {}
        }
    }

    fn line_feed(&mut self) {
        self.pending_wrap = false;
        if self.row == self.scroll_bottom {
            self.scroll_up(1);
        } else if self.row + 1 < self.rows {
            self.row += 1;
        }
    }

    fn reverse_index(&mut self) {
        self.pending_wrap = false;
        if self.row == self.scroll_top {
            self.scroll_down(1);
        } else if self.row > 0 {
            self.row -= 1;
        }
    }

    fn scroll_up(&mut self, n: usize) {
        let (top, bot) = (self.scroll_top, self.scroll_bottom);
        let attrs = self.attrs.clone();
        let cols = self.cols;
        let g = self.grid();
        for _ in 0..n.min(bot - top + 1) {
            g.remove(top);
            g.insert(bot, vec![Cell::blank(&attrs); cols]);
        }
    }

    fn scroll_down(&mut self, n: usize) {
        let (top, bot) = (self.scroll_top, self.scroll_bottom);
        let attrs = self.attrs.clone();
        let cols = self.cols;
        let g = self.grid();
        for _ in 0..n.min(bot - top + 1) {
            g.remove(bot);
            g.insert(top, vec![Cell::blank(&attrs); cols]);
        }
    }

    fn print(&mut self, ch: char) {
        let w = char_width(ch);
        if w == 0 {
            let idx = if self.pending_wrap {
                self.cols - 1
            } else if self.col > 0 {
                self.col - 1
            } else {
                return;
            };
            let row = self.row;
            let g = self.grid();
            let mut idx = idx;
            if g[row][idx].width == 0 && g[row][idx].text.is_empty() && idx > 0 {
                idx -= 1;
            }
            g[row][idx].text.push(ch);
            return;
        }
        let w = w as usize;
        if self.pending_wrap {
            self.pending_wrap = false;
            self.col = 0;
            self.line_feed();
        }
        if self.col + w > self.cols {
            if self.autowrap {
                self.col = 0;
                self.line_feed();
            } else {
                self.col = self.cols.saturating_sub(w);
            }
        }
        let (row, col) = (self.row, self.col);
        let attrs = self.attrs.clone();
        let cols = self.cols;
        let g = self.grid();
        clear_wide_halves(&mut g[row], col, cols);
        if w == 2 && col + 1 < cols {
            clear_wide_halves(&mut g[row], col + 1, cols);
        }
        g[row][col] = Cell {
            text: ch.to_string(),
            width: w as u8,
            attrs: attrs.clone(),
        };
        if w == 2 && col + 1 < cols {
            g[row][col + 1] = Cell {
                text: String::new(),
                width: 0,
                attrs,
            };
        }
        if col + w >= cols {
            self.pending_wrap = self.autowrap;
            self.col = cols - 1;
        } else {
            self.col += w;
        }
    }

    fn save_cursor(&mut self) {
        self.saved = Some(SavedCursor {
            row: self.row,
            col: self.col,
            attrs: self.attrs.clone(),
        });
    }

    fn restore_cursor(&mut self) {
        if let Some(s) = self.saved.clone() {
            self.row = s.row.min(self.rows - 1);
            self.col = s.col.min(self.cols - 1);
            self.attrs = s.attrs;
            self.pending_wrap = false;
        }
    }

    fn exec_csi(&mut self, seq: &[u8], final_byte: u8) {
        let private = seq.first() == Some(&b'?');
        let body = if private { &seq[1..] } else { seq };
        let text = String::from_utf8_lossy(body).into_owned();
        let params: Vec<u16> = text
            .split(';')
            .map(|p| {
                p.split(':')
                    .next()
                    .unwrap_or("")
                    .parse::<u16>()
                    .unwrap_or(0)
            })
            .collect();
        let p = |i: usize, default: u16| -> u16 {
            match params.get(i) {
                Some(&0) | None => default,
                Some(&v) => v,
            }
        };
        let n = |i: usize| p(i, 1) as usize;

        if private {
            if final_byte == b'h' || final_byte == b'l' {
                let set = final_byte == b'h';
                for m in &params {
                    match m {
                        25 => self.cursor_visible = set,
                        7 => self.autowrap = set,
                        2004 => self.bracketed_paste = set,
                        1 => self.app_cursor_keys = set,
                        47 | 1047 | 1049 => self.set_alt(set, *m == 1049),
                        _ => {}
                    }
                }
            }
            return;
        }
        if seq.first() == Some(&b'>') {
            return;
        }

        match final_byte {
            b'A' => {
                self.row = self.row.saturating_sub(n(0));
                self.pending_wrap = false;
            }
            b'B' => {
                self.row = (self.row + n(0)).min(self.rows - 1);
                self.pending_wrap = false;
            }
            b'C' => {
                self.col = (self.col + n(0)).min(self.cols - 1);
                self.pending_wrap = false;
            }
            b'D' => {
                self.col = self.col.saturating_sub(n(0));
                self.pending_wrap = false;
            }
            b'E' => {
                self.row = (self.row + n(0)).min(self.rows - 1);
                self.col = 0;
                self.pending_wrap = false;
            }
            b'F' => {
                self.row = self.row.saturating_sub(n(0));
                self.col = 0;
                self.pending_wrap = false;
            }
            b'G' | b'`' => {
                self.col = (n(0) - 1).min(self.cols - 1);
                self.pending_wrap = false;
            }
            b'd' => {
                self.row = (n(0) - 1).min(self.rows - 1);
                self.pending_wrap = false;
            }
            b'H' | b'f' => {
                self.row = (n(0) - 1).min(self.rows - 1);
                self.col = (n(1) - 1).min(self.cols - 1);
                self.pending_wrap = false;
            }
            b'J' => self.erase_display(params.first().copied().unwrap_or(0)),
            b'K' => self.erase_line(params.first().copied().unwrap_or(0)),
            b'@' => self.insert_chars(n(0)),
            b'P' => self.delete_chars(n(0)),
            b'X' => self.erase_chars(n(0)),
            b'L' => self.insert_lines(n(0)),
            b'M' => self.delete_lines(n(0)),
            b'S' => self.scroll_up(n(0)),
            b'T' => self.scroll_down(n(0)),
            b'm' => self.sgr(&text),
            b'r' => {
                let top = (n(0) - 1).min(self.rows - 1);
                let bot = (p(1, self.rows as u16) as usize - 1).min(self.rows - 1);
                if top < bot {
                    self.scroll_top = top;
                    self.scroll_bottom = bot;
                } else {
                    self.scroll_top = 0;
                    self.scroll_bottom = self.rows - 1;
                }
                self.row = 0;
                self.col = 0;
                self.pending_wrap = false;
            }
            b's' => self.save_cursor(),
            b'u' => self.restore_cursor(),
            b'n' if params.first() == Some(&6) => {
                let reply = format!("\x1b[{};{}R", self.row + 1, self.col + 1);
                self.replies.extend_from_slice(reply.as_bytes());
            }
            b'c' => self.replies.extend_from_slice(b"\x1b[?62;22c"),
            _ => {}
        }
    }

    fn set_alt(&mut self, on: bool, is_1049: bool) {
        if on && !self.alt_active {
            if is_1049 {
                self.save_cursor();
            }
            self.alt_active = true;
            let attrs = self.attrs.clone();
            self.alt = vec![vec![Cell::blank(&attrs); self.cols]; self.rows];
            if is_1049 {
                self.row = 0;
                self.col = 0;
            }
            self.pending_wrap = false;
        } else if !on && self.alt_active {
            self.alt_active = false;
            if is_1049 {
                self.restore_cursor();
            }
            self.pending_wrap = false;
        }
    }

    fn erase_display(&mut self, mode: u16) {
        let (row, col) = (self.row, self.col);
        let attrs = self.attrs.clone();
        let cols = self.cols;
        let rows = self.rows;
        let g = self.grid();
        match mode {
            0 => {
                for cell in &mut g[row][col..cols] {
                    *cell = Cell::blank(&attrs);
                }
                for line in &mut g[row + 1..rows] {
                    *line = vec![Cell::blank(&attrs); cols];
                }
            }
            1 => {
                for line in &mut g[0..row] {
                    *line = vec![Cell::blank(&attrs); cols];
                }
                for cell in &mut g[row][0..=col.min(cols - 1)] {
                    *cell = Cell::blank(&attrs);
                }
            }
            2 | 3 => {
                for line in &mut g[0..rows] {
                    *line = vec![Cell::blank(&attrs); cols];
                }
            }
            _ => {}
        }
    }

    fn erase_line(&mut self, mode: u16) {
        let (row, col) = (self.row, self.col);
        let attrs = self.attrs.clone();
        let cols = self.cols;
        let g = self.grid();
        let (a, b) = match mode {
            0 => (col, cols),
            1 => (0, col + 1),
            _ => (0, cols),
        };
        for cell in &mut g[row][a..b.min(cols)] {
            *cell = Cell::blank(&attrs);
        }
    }

    fn insert_chars(&mut self, n: usize) {
        let (row, col) = (self.row, self.col);
        let attrs = self.attrs.clone();
        let cols = self.cols;
        let g = self.grid();
        for _ in 0..n.min(cols) {
            g[row].insert(col, Cell::blank(&attrs));
            g[row].truncate(cols);
        }
        self.pending_wrap = false;
    }

    fn delete_chars(&mut self, n: usize) {
        let (row, col) = (self.row, self.col);
        let attrs = self.attrs.clone();
        let cols = self.cols;
        let g = self.grid();
        for _ in 0..n.min(cols - col) {
            g[row].remove(col);
            g[row].push(Cell::blank(&attrs));
        }
        self.pending_wrap = false;
    }

    fn erase_chars(&mut self, n: usize) {
        let (row, col) = (self.row, self.col);
        let attrs = self.attrs.clone();
        let cols = self.cols;
        let g = self.grid();
        for cell in &mut g[row][col..(col + n).min(cols)] {
            *cell = Cell::blank(&attrs);
        }
        self.pending_wrap = false;
    }

    fn insert_lines(&mut self, n: usize) {
        if self.row < self.scroll_top || self.row > self.scroll_bottom {
            return;
        }
        let (row, bot) = (self.row, self.scroll_bottom);
        let attrs = self.attrs.clone();
        let cols = self.cols;
        let g = self.grid();
        for _ in 0..n.min(bot - row + 1) {
            g.remove(bot);
            g.insert(row, vec![Cell::blank(&attrs); cols]);
        }
        self.col = 0;
    }

    fn delete_lines(&mut self, n: usize) {
        if self.row < self.scroll_top || self.row > self.scroll_bottom {
            return;
        }
        let (row, bot) = (self.row, self.scroll_bottom);
        let attrs = self.attrs.clone();
        let cols = self.cols;
        let g = self.grid();
        for _ in 0..n.min(bot - row + 1) {
            g.remove(row);
            g.insert(bot, vec![Cell::blank(&attrs); cols]);
        }
        self.col = 0;
    }

    fn sgr(&mut self, text: &str) {
        let raw: Vec<&str> = if text.is_empty() {
            vec!["0"]
        } else {
            text.split(';').collect()
        };
        let mut i = 0;
        while i < raw.len() {
            let item = raw[i];
            if item.contains(':') {
                let parts: Vec<u16> = item
                    .split(':')
                    .map(|x| x.parse::<u16>().unwrap_or(0))
                    .collect();
                match parts.first().copied().unwrap_or(0) {
                    38 | 48 => {
                        let fg = parts[0] == 38;
                        let color = if parts.get(1) == Some(&5) {
                            parts.get(2).map(|n| format!("i{n}"))
                        } else if parts.get(1) == Some(&2) {
                            let rgb = &parts[2..];
                            let rgb = if rgb.len() == 4 { &rgb[1..] } else { rgb };
                            if rgb.len() >= 3 {
                                Some(format!("#{:02x}{:02x}{:02x}", rgb[0], rgb[1], rgb[2]))
                            } else {
                                None
                            }
                        } else {
                            None
                        };
                        if fg {
                            self.attrs.fg = color;
                        } else {
                            self.attrs.bg = color;
                        }
                    }
                    4 => self.attrs.underline = parts.get(1) != Some(&0),
                    _ => {}
                }
                i += 1;
                continue;
            }
            let v: u16 = item.parse().unwrap_or(0);
            match v {
                0 => self.attrs = Attrs::default(),
                1 => self.attrs.bold = true,
                2 => self.attrs.faint = true,
                3 => self.attrs.italic = true,
                4 => self.attrs.underline = true,
                7 => self.attrs.inverse = true,
                8 => self.attrs.hidden = true,
                9 => self.attrs.strike = true,
                22 => {
                    self.attrs.bold = false;
                    self.attrs.faint = false;
                }
                23 => self.attrs.italic = false,
                24 => self.attrs.underline = false,
                27 => self.attrs.inverse = false,
                28 => self.attrs.hidden = false,
                29 => self.attrs.strike = false,
                30..=37 => self.attrs.fg = Some((v - 30).to_string()),
                90..=97 => self.attrs.fg = Some((v - 90 + 8).to_string()),
                39 => self.attrs.fg = None,
                40..=47 => self.attrs.bg = Some((v - 40).to_string()),
                100..=107 => self.attrs.bg = Some((v - 100 + 8).to_string()),
                49 => self.attrs.bg = None,
                38 | 48 => {
                    let fg = v == 38;
                    let mut color = None;
                    if raw.get(i + 1) == Some(&"5") {
                        if let Some(n) = raw.get(i + 2) {
                            color = Some(format!("i{}", n.parse::<u16>().unwrap_or(0)));
                        }
                        i += 2;
                    } else if raw.get(i + 1) == Some(&"2") {
                        let r = raw.get(i + 2).and_then(|x| x.parse::<u16>().ok());
                        let g = raw.get(i + 3).and_then(|x| x.parse::<u16>().ok());
                        let b = raw.get(i + 4).and_then(|x| x.parse::<u16>().ok());
                        if let (Some(r), Some(g), Some(b)) = (r, g, b) {
                            color = Some(format!("#{r:02x}{g:02x}{b:02x}"));
                        }
                        i += 4;
                    }
                    if fg {
                        self.attrs.fg = color;
                    } else {
                        self.attrs.bg = color;
                    }
                }
                _ => {}
            }
            i += 1;
        }
    }

    pub fn snapshot(&self) -> GridSnapshot {
        let g = if self.alt_active {
            &self.alt
        } else {
            &self.primary
        };
        let mut lines = Vec::with_capacity(self.rows);
        let mut attrs = Vec::new();
        for (r, line) in g.iter().enumerate() {
            let mut text = String::new();
            for cell in line {
                if cell.width == 0 && cell.text.is_empty() {
                    continue;
                }
                text.push_str(&cell.text);
            }
            lines.push(text.trim_end().to_string());

            let mut c = 0usize;
            while c < line.len() {
                let a = &line[c].attrs;
                if *a == Attrs::default() {
                    c += 1;
                    continue;
                }
                let start = c;
                while c < line.len() && line[c].attrs == *a {
                    c += 1;
                }
                attrs.push(AttrRun {
                    row: r as u16,
                    col: start as u16,
                    len: (c - start) as u16,
                    attrs: a.clone(),
                });
            }
        }
        let mut osc_events = self.osc_events.clone();
        if matches!(self.state, State::Osc | State::OscEsc) {
            let payload = String::from_utf8_lossy(&self.seq).into_owned();
            osc_events.push(OscEvent {
                offset: self.seq_start,
                kind: osc_kind(&payload).into(),
                payload,
                terminator: "none".into(),
                oversize: self.osc_oversize,
            });
        }
        GridSnapshot {
            cols: self.cols as u16,
            rows: self.rows as u16,
            cursor: CursorState {
                row: self.row as u16,
                col: self.col as u16,
                visible: self.cursor_visible,
            },
            modes: Modes {
                alt_screen: self.alt_active,
                autowrap: self.autowrap,
                bracketed_paste: self.bracketed_paste,
                app_cursor_keys: self.app_cursor_keys,
            },
            title: self.title.clone(),
            lines,
            attrs,
            osc_events,
            replies_hex: self.replies.iter().map(|b| format!("{b:02x}")).collect(),
        }
    }
}

fn osc_kind(payload: &str) -> &'static str {
    if payload.starts_with("133;") || payload == "133" {
        "osc133"
    } else if payload.starts_with("633;") || payload == "633" {
        "osc633"
    } else if payload.starts_with("7;") {
        "osc7"
    } else if payload.starts_with("0;") || payload.starts_with("2;") {
        "title"
    } else {
        "other"
    }
}

fn clear_wide_halves(line: &mut [Cell], col: usize, cols: usize) {
    if col >= cols {
        return;
    }
    if line[col].width == 0 && line[col].text.is_empty() && col > 0 {
        line[col - 1] = Cell {
            text: " ".into(),
            width: 1,
            attrs: Attrs::default(),
        };
    }
    if line[col].width == 2 && col + 1 < cols {
        line[col + 1] = Cell {
            text: " ".into(),
            width: 1,
            attrs: Attrs::default(),
        };
    }
}

/// Run the reference model over input fed in the given chunk sizes (cycled).
pub fn run_chunked(cols: u16, rows: u16, input: &[u8], chunks: &[usize]) -> GridSnapshot {
    let mut vt = RefVt::new(cols, rows);
    if chunks.is_empty() {
        vt.feed(input);
    } else {
        let mut i = 0;
        let mut k = 0;
        while i < input.len() {
            let n = chunks[k % chunks.len()].max(1);
            let end = (i + n).min(input.len());
            vt.feed(&input[i..end]);
            i = end;
            k += 1;
        }
    }
    vt.finish();
    vt.snapshot()
}
