//! Headless-terminal view contract for RXTerm V2.
//!
//! This crate defines the types and [`VtView`] trait that the M2 headless VT
//! (`alacritty_terminal`-based) will implement, and that `rx-shellint`,
//! `rx-history`, and bug capture code against.
//!
//! # Invariants
//!
//! - **Absolute line numbers** ([`AbsLine`]) are monotonic within a session:
//!   they never decrease, are never reused, and are never renumbered when
//!   scrollback evicts old lines.
//! - On eviction, [`VtView::oldest_retained`] moves forward. [`VtView::clean_text`]
//!   reports `partial = true` when any part of the requested range was evicted
//!   (or cleared).
//! - [`VtView::generation`] increments on resize reflow, ED 3 (clear scrollback),
//!   and RIS. Callers store the generation with line anchors and treat a
//!   mismatch as unreliable.
//! - Alternate-screen lines never enter primary scrollback numbering.
//! - Clean text contains no escape sequences (no CSI/OSC/DCS/C1).
//! - The view is owned by one thread: [`VtView`] requires [`Send`], not [`Sync`].
//!
//! [`StubVt`] is a dependency-free test double with a plain line buffer.

mod stub;

pub use stub::StubVt;

/// Absolute line number within one session.
///
/// Monotonic: it never decreases and is never reused. Line `0` is the first
/// line the session ever produced. Eviction does not renumber surviving lines.
pub type AbsLine = u64;

/// Half-open absolute line range `[start, end)`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct LineRange {
    /// Inclusive start.
    pub start: AbsLine,
    /// Exclusive end.
    pub end: AbsLine,
}

impl LineRange {
    /// Create a range `[start, end)`.
    #[inline]
    pub const fn new(start: AbsLine, end: AbsLine) -> Self {
        Self { start, end }
    }
}

/// Kind of shell-integration mark whose absolute line was recorded at feed time.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MarkKind {
    PromptStart,
    CommandStart,
    OutputStart,
    CommandEnd,
    Cwd,
}

impl MarkKind {
    /// All mark kinds, in declaration order.
    pub const ALL: [MarkKind; 5] = [
        MarkKind::PromptStart,
        MarkKind::CommandStart,
        MarkKind::OutputStart,
        MarkKind::CommandEnd,
        MarkKind::Cwd,
    ];

    #[inline]
    fn index(self) -> usize {
        match self {
            MarkKind::PromptStart => 0,
            MarkKind::CommandStart => 1,
            MarkKind::OutputStart => 2,
            MarkKind::CommandEnd => 3,
            MarkKind::Cwd => 4,
        }
    }
}

/// One clean logical line from the primary scrollback (or a visible screen row).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CleanLine {
    pub line: AbsLine,
    /// Plain text: no CSI/OSC/DCS, trailing blanks trimmed, wide-char spacer
    /// cells dropped, progress-bar and `\r` redraws collapsed to their final
    /// state.
    pub text: String,
    /// True if this line continued from the previous one by autowrap (soft wrap).
    pub wrapped: bool,
}

/// Which screen buffer is active.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ScreenKind {
    Primary,
    Alternate,
}

/// Result of [`VtView::clean_text`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RangeText {
    /// Lines still retained, in absolute-line order. Empty if the whole range
    /// was evicted (or the range is empty / not yet written).
    pub lines: Vec<CleanLine>,
    /// Part of the requested range was evicted from scrollback (or cleared).
    pub partial: bool,
    /// Oldest absolute line still retained at the time of the call.
    pub oldest_retained: AbsLine,
}

/// Visible rows of a screen (primary or captured alternate).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScreenText {
    /// Visible rows only, top to bottom.
    pub lines: Vec<CleanLine>,
    pub cols: u16,
    pub rows: u16,
}

/// Headless VT view: feed PTY output and query clean text / line anchors.
///
/// Owned by one thread (the session tap consumer). Implementors must be
/// [`Send`]; [`Sync`] is not required.
pub trait VtView: Send {
    /// Feed raw PTY output. Called by the session tap, in stream order.
    fn feed(&mut self, bytes: &[u8]);

    /// Record a resize so reflow can be tracked.
    ///
    /// A real VT that reflows wrapped lines must increment [`Self::generation`].
    fn resize(&mut self, cols: u16, rows: u16);

    /// Absolute line of the cursor recorded for `mark` at the last feed that
    /// observed that mark (OSC boundary).
    ///
    /// `rx-shellint` calls this right after feeding the bytes that contain the
    /// mark. The returned line is the cursor's absolute line at that moment.
    fn line_at_mark(&self, mark: MarkKind) -> AbsLine;

    /// Absolute line of the cursor now.
    fn cursor_line(&self) -> AbsLine;

    /// Clean text for `[range.start, range.end)`.
    ///
    /// Never fails; reports eviction via [`RangeText::partial`]. Soft-wrapped
    /// physical rows are exposed as separate [`CleanLine`]s with
    /// [`CleanLine::wrapped`] set; callers may join them into logical lines.
    /// Returned text never contains escape sequences.
    fn clean_text(&self, range: LineRange) -> RangeText;

    /// Final screen of a full-screen app: the alternate-screen contents captured
    /// just before the app left the alternate screen.
    ///
    /// Returns `None` if no alt screen was captured since the last call or since
    /// session start. Consuming (take) semantics: a successful call clears the
    /// stored capture so a later call returns `None` until the next exit.
    ///
    /// # API note
    ///
    /// Takes `&mut self` (unlike a pure peek) so the capture can be cleared after
    /// hand-off. Alternate-screen lines never enter primary scrollback numbering.
    fn final_alt_screen(&mut self) -> Option<ScreenText>;

    /// Which screen is active now.
    fn screen_kind(&self) -> ScreenKind;

    /// Configured scrollback depth in lines (primary screen).
    fn scrollback_depth(&self) -> usize;

    /// Oldest absolute line still retained.
    fn oldest_retained(&self) -> AbsLine;

    /// Generation counter for line-anchor validity.
    ///
    /// Incremented whenever retained line geometry is invalidated: resize
    /// reflow, ED 3 (clear scrollback), or RIS. Callers compare the generation
    /// stored with an anchor against the current one.
    fn generation(&self) -> u64;
}
