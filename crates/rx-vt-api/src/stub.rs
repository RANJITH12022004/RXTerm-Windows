//! [`StubVt`]: a plain line-buffer test double for [`crate::VtView`].

use std::collections::VecDeque;

use crate::{AbsLine, CleanLine, LineRange, MarkKind, RangeText, ScreenKind, ScreenText, VtView};

/// Default primary scrollback depth (matches the UI default of 10_000 lines).
pub const DEFAULT_SCROLLBACK_DEPTH: usize = 10_000;

/// Default terminal size used by [`StubVt::with_defaults`].
pub const DEFAULT_COLS: u16 = 80;
pub const DEFAULT_ROWS: u16 = 24;

/// Dependency-free VT test double.
///
/// - Treats each `\n`-terminated line as clean text (no escape parsing).
/// - Numbers lines from `0`; never renumbers on eviction.
/// - Honours a configurable scrollback depth with FIFO eviction.
/// - Ignores feed bytes while the alternate screen is active (they never enter
///   primary scrollback numbering).
/// - Exposes helpers so tests can record marks, bump generation, and set a
///   final alternate screen.
#[derive(Debug)]
pub struct StubVt {
    cols: u16,
    rows: u16,
    scrollback_depth: usize,
    /// Completed primary lines as `(abs_line, text)`, oldest at the front.
    lines: VecDeque<(AbsLine, String)>,
    /// Absolute number of the next completed line (also the cursor line while
    /// composing the current partial row on the primary screen).
    next_line: AbsLine,
    /// Incomplete primary-screen row (bytes since the last `\n`).
    partial: String,
    oldest_retained: AbsLine,
    generation: u64,
    /// Last absolute cursor line recorded per [`MarkKind`].
    marks: [Option<AbsLine>; 5],
    screen_kind: ScreenKind,
    final_alt: Option<ScreenText>,
}

impl StubVt {
    /// Create a stub with the given size and scrollback depth.
    pub fn new(cols: u16, rows: u16, scrollback_depth: usize) -> Self {
        Self {
            cols,
            rows,
            scrollback_depth,
            lines: VecDeque::new(),
            next_line: 0,
            partial: String::new(),
            oldest_retained: 0,
            generation: 0,
            marks: [None; 5],
            screen_kind: ScreenKind::Primary,
            final_alt: None,
        }
    }

    /// Create a stub with 80×24 and [`DEFAULT_SCROLLBACK_DEPTH`].
    pub fn with_defaults() -> Self {
        Self::new(DEFAULT_COLS, DEFAULT_ROWS, DEFAULT_SCROLLBACK_DEPTH)
    }

    /// Snapshot the current cursor line as the value returned by
    /// [`VtView::line_at_mark`] for `kind`.
    ///
    /// A real VT records this when OSC mark bytes are fed; the stub has no OSC
    /// parser, so tests call this explicitly after the relevant feed.
    pub fn note_mark(&mut self, kind: MarkKind) {
        self.marks[kind.index()] = Some(self.cursor_line());
    }

    /// Increment [`VtView::generation`] (tests for ED 3 / RIS / reflow).
    pub fn bump_generation(&mut self) {
        self.generation = self.generation.saturating_add(1);
    }

    /// Clear primary scrollback like ED 3 / RIS scrollback wipe.
    ///
    /// Surviving absolute numbers are never reused: [`VtView::oldest_retained`]
    /// advances to [`VtView::cursor_line`], and generation is bumped.
    pub fn clear_scrollback(&mut self) {
        self.lines.clear();
        self.partial.clear();
        self.oldest_retained = self.next_line;
        self.bump_generation();
    }

    /// Switch between primary and alternate screens.
    ///
    /// Entering alternate does not change primary numbering. Leaving alternate
    /// does not by itself invent a final screen; call [`Self::set_final_alt_screen`]
    /// (or set one before leaving) so [`VtView::final_alt_screen`] can return it.
    pub fn set_screen_kind(&mut self, kind: ScreenKind) {
        self.screen_kind = kind;
    }

    /// Store a final alternate-screen capture for the next
    /// [`VtView::final_alt_screen`] take.
    pub fn set_final_alt_screen(&mut self, screen: ScreenText) {
        self.final_alt = Some(screen);
    }

    /// Current cols × rows (updated by [`VtView::resize`]).
    pub fn size(&self) -> (u16, u16) {
        (self.cols, self.rows)
    }

    fn push_completed_line(&mut self, mut text: String) {
        if text.ends_with('\r') {
            text.pop();
        }
        trim_trailing_blanks(&mut text);
        let line = self.next_line;
        self.next_line = self.next_line.saturating_add(1);
        self.lines.push_back((line, text));
        self.evict_overflow();
    }

    fn evict_overflow(&mut self) {
        while self.lines.len() > self.scrollback_depth {
            self.lines.pop_front();
        }
        self.sync_oldest_retained();
    }

    fn sync_oldest_retained(&mut self) {
        self.oldest_retained = match self.lines.front() {
            Some((n, _)) => *n,
            None => self.next_line,
        };
    }
}

impl VtView for StubVt {
    fn feed(&mut self, bytes: &[u8]) {
        // Alternate-screen bytes never enter primary scrollback numbering.
        if self.screen_kind == ScreenKind::Alternate {
            return;
        }

        let text = String::from_utf8_lossy(bytes);
        self.partial.push_str(&text);

        while let Some(idx) = self.partial.find('\n') {
            let line = self.partial[..idx].to_string();
            self.partial = self.partial[idx + 1..].to_string();
            self.push_completed_line(line);
        }
    }

    fn resize(&mut self, cols: u16, rows: u16) {
        self.cols = cols;
        self.rows = rows;
        // Reflow invalidates line geometry; bump generation.
        self.bump_generation();
    }

    fn line_at_mark(&self, mark: MarkKind) -> AbsLine {
        self.marks[mark.index()].unwrap_or_else(|| self.cursor_line())
    }

    fn cursor_line(&self) -> AbsLine {
        self.next_line
    }

    fn clean_text(&self, range: LineRange) -> RangeText {
        let oldest = self.oldest_retained();
        let partial = range.start < range.end && range.start < oldest;

        let mut lines = Vec::new();
        if range.start < range.end {
            let from = range.start.max(oldest);
            for (n, text) in &self.lines {
                if *n < from {
                    continue;
                }
                if *n >= range.end {
                    break;
                }
                lines.push(CleanLine {
                    line: *n,
                    text: text.clone(),
                    wrapped: false,
                });
            }
        }

        RangeText {
            lines,
            partial,
            oldest_retained: oldest,
        }
    }

    fn final_alt_screen(&mut self) -> Option<ScreenText> {
        self.final_alt.take()
    }

    fn screen_kind(&self) -> ScreenKind {
        self.screen_kind
    }

    fn scrollback_depth(&self) -> usize {
        self.scrollback_depth
    }

    fn oldest_retained(&self) -> AbsLine {
        self.oldest_retained
    }

    fn generation(&self) -> u64 {
        self.generation
    }
}

fn trim_trailing_blanks(s: &mut String) {
    let trimmed = s.trim_end_matches([' ', '\t']);
    s.truncate(trimmed.len());
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{CleanLine, LineRange, MarkKind, ScreenKind, ScreenText, VtView};

    fn feed_lines(vt: &mut StubVt, lines: &[&str]) {
        for line in lines {
            let mut chunk = String::from(*line);
            chunk.push('\n');
            vt.feed(chunk.as_bytes());
        }
    }

    #[test]
    fn lines_number_from_zero_and_are_monotonic() {
        let mut vt = StubVt::new(80, 24, 100);
        vt.feed(b"one\ntwo\nthree\n");
        let text = vt.clean_text(LineRange::new(0, 3));
        assert!(!text.partial);
        assert_eq!(
            text.lines
                .iter()
                .map(|l| (l.line, l.text.as_str()))
                .collect::<Vec<_>>(),
            vec![(0, "one"), (1, "two"), (2, "three")]
        );
        assert_eq!(vt.cursor_line(), 3);
        assert_eq!(vt.oldest_retained(), 0);
    }

    #[test]
    fn eviction_never_renumbers_and_oldest_retained_moves() {
        let mut vt = StubVt::new(80, 24, 3);
        feed_lines(&mut vt, &["a", "b", "c", "d", "e"]);

        assert_eq!(vt.oldest_retained(), 2);
        assert_eq!(vt.cursor_line(), 5);

        let mid = vt.clean_text(LineRange::new(2, 5));
        assert!(!mid.partial);
        assert_eq!(
            mid.lines
                .iter()
                .map(|l| (l.line, l.text.as_str()))
                .collect::<Vec<_>>(),
            vec![(2, "c"), (3, "d"), (4, "e")]
        );

        // Surviving lines keep absolute numbers 2..=4; 0 and 1 are gone.
        let early = vt.clean_text(LineRange::new(0, 5));
        assert!(early.partial);
        assert_eq!(early.oldest_retained, 2);
        assert_eq!(
            early.lines.iter().map(|l| l.line).collect::<Vec<_>>(),
            vec![2, 3, 4]
        );

        // Absolute numbers are never reused after further eviction.
        feed_lines(&mut vt, &["f"]);
        assert_eq!(vt.oldest_retained(), 3);
        let again = vt.clean_text(LineRange::new(0, 10));
        assert!(again.partial);
        assert_eq!(
            again
                .lines
                .iter()
                .map(|l| (l.line, l.text.as_str()))
                .collect::<Vec<_>>(),
            vec![(3, "d"), (4, "e"), (5, "f")]
        );
    }

    #[test]
    fn clean_text_partial_for_fully_evicted_range() {
        let mut vt = StubVt::new(80, 24, 2);
        feed_lines(&mut vt, &["a", "b", "c", "d"]);
        let text = vt.clean_text(LineRange::new(0, 2));
        assert!(text.partial);
        assert!(text.lines.is_empty());
        assert_eq!(text.oldest_retained, 2);
    }

    #[test]
    fn generation_bumps_on_resize_and_clear_scrollback() {
        let mut vt = StubVt::with_defaults();
        assert_eq!(vt.generation(), 0);

        vt.feed(b"keep\nme\n");
        vt.resize(100, 40);
        assert_eq!(vt.generation(), 1);
        assert_eq!(vt.size(), (100, 40));

        // Lines still present with same absolute numbers after resize (stub does
        // not reflow text; it only bumps generation).
        let text = vt.clean_text(LineRange::new(0, 2));
        assert_eq!(text.lines.len(), 2);
        assert_eq!(text.lines[0].line, 0);

        vt.clear_scrollback();
        assert_eq!(vt.generation(), 2);
        assert_eq!(vt.oldest_retained(), vt.cursor_line());
        assert!(vt.clean_text(LineRange::new(0, 2)).lines.is_empty());
        assert!(vt.clean_text(LineRange::new(0, 2)).partial);

        // Future lines continue the absolute sequence; numbers are not reused.
        let cursor_before = vt.cursor_line();
        vt.feed(b"after-clear\n");
        assert_eq!(vt.cursor_line(), cursor_before + 1);
        let after = vt.clean_text(LineRange::new(cursor_before, cursor_before + 1));
        assert_eq!(after.lines[0].line, cursor_before);
        assert_eq!(after.lines[0].text, "after-clear");
    }

    #[test]
    fn bump_generation_is_manual_for_tests() {
        let mut vt = StubVt::with_defaults();
        vt.bump_generation();
        vt.bump_generation();
        assert_eq!(vt.generation(), 2);
    }

    #[test]
    fn alt_screen_feed_does_not_enter_primary_numbering() {
        let mut vt = StubVt::new(80, 24, 100);
        vt.feed(b"primary\n");
        assert_eq!(vt.cursor_line(), 1);

        vt.set_screen_kind(ScreenKind::Alternate);
        assert_eq!(vt.screen_kind(), ScreenKind::Alternate);
        vt.feed(b"vim noise\nmore\n");
        // Primary numbering frozen.
        assert_eq!(vt.cursor_line(), 1);
        assert_eq!(vt.clean_text(LineRange::new(0, 10)).lines.len(), 1);

        vt.set_final_alt_screen(ScreenText {
            lines: vec![CleanLine {
                line: 0,
                text: "final vim".into(),
                wrapped: false,
            }],
            cols: 80,
            rows: 24,
        });
        vt.set_screen_kind(ScreenKind::Primary);

        let captured = vt.final_alt_screen();
        assert_eq!(
            captured.as_ref().map(|s| s.lines[0].text.as_str()),
            Some("final vim")
        );
        // Take semantics: second call is empty.
        assert!(vt.final_alt_screen().is_none());

        vt.feed(b"back\n");
        assert_eq!(vt.cursor_line(), 2);
        let text = vt.clean_text(LineRange::new(0, 2));
        assert_eq!(
            text.lines
                .iter()
                .map(|l| l.text.as_str())
                .collect::<Vec<_>>(),
            vec!["primary", "back"]
        );
    }

    #[test]
    fn note_mark_records_cursor_line_per_kind() {
        let mut vt = StubVt::new(80, 24, 100);
        vt.feed(b"prompt> ");
        vt.note_mark(MarkKind::PromptStart);
        assert_eq!(vt.line_at_mark(MarkKind::PromptStart), 0);

        vt.feed(b"echo hi\n");
        vt.note_mark(MarkKind::OutputStart);
        assert_eq!(vt.line_at_mark(MarkKind::OutputStart), 1);

        vt.feed(b"hi\n");
        vt.note_mark(MarkKind::CommandEnd);
        assert_eq!(vt.line_at_mark(MarkKind::CommandEnd), 2);

        // Un-noted kinds fall back to the current cursor line.
        assert_eq!(vt.line_at_mark(MarkKind::Cwd), vt.cursor_line());
    }

    #[test]
    fn clean_text_has_no_escape_sequences_for_plain_feed() {
        let mut vt = StubVt::with_defaults();
        vt.feed(b"hello world  \n");
        let text = vt.clean_text(LineRange::new(0, 1));
        assert_eq!(text.lines[0].text, "hello world");
        for line in &text.lines {
            assert!(
                !line
                    .text
                    .chars()
                    .any(|c| c == '\u{001b}' || ('\u{0080}'..='\u{009f}').contains(&c)),
                "clean text must not contain ESC or C1 controls: {:?}",
                line.text
            );
        }
    }

    #[test]
    fn stub_is_send() {
        fn assert_send<T: Send>() {}
        assert_send::<StubVt>();
    }

    #[test]
    fn scrollback_depth_is_honoured() {
        let vt = StubVt::new(40, 12, 7);
        assert_eq!(vt.scrollback_depth(), 7);
        let defaults = StubVt::with_defaults();
        assert_eq!(defaults.scrollback_depth(), DEFAULT_SCROLLBACK_DEPTH);
    }

    #[test]
    fn empty_range_is_not_partial() {
        let vt = StubVt::with_defaults();
        let text = vt.clean_text(LineRange::new(3, 3));
        assert!(!text.partial);
        assert!(text.lines.is_empty());
    }
}
