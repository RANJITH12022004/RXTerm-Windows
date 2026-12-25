//! Terminal size helpers.

use portable_pty::PtySize;

/// Minimum cols/rows accepted after clamping (spec §3.3).
pub const MIN_COLS: u16 = 2;
pub const MIN_ROWS: u16 = 1;

/// RXTerm terminal size (cols/rows plus optional cell pixel metrics).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TermSize {
    pub cols: u16,
    pub rows: u16,
    pub pixel_width: u16,
    pub pixel_height: u16,
}

impl TermSize {
    pub fn new(cols: u16, rows: u16) -> Self {
        Self {
            cols,
            rows,
            pixel_width: 0,
            pixel_height: 0,
        }
    }

    pub fn with_pixels(cols: u16, rows: u16, pixel_width: u16, pixel_height: u16) -> Self {
        Self {
            cols,
            rows,
            pixel_width,
            pixel_height,
        }
    }

    /// Clamp to at least [`MIN_COLS`] × [`MIN_ROWS`].
    pub fn clamp(self) -> Self {
        Self {
            cols: self.cols.max(MIN_COLS),
            rows: self.rows.max(MIN_ROWS),
            pixel_width: self.pixel_width,
            pixel_height: self.pixel_height,
        }
    }

    /// True when cols/rows match (pixel metrics ignored).
    pub fn same_cells(&self, other: &Self) -> bool {
        self.cols == other.cols && self.rows == other.rows
    }
}

impl Default for TermSize {
    fn default() -> Self {
        Self::new(80, 24)
    }
}

impl From<TermSize> for PtySize {
    fn from(value: TermSize) -> Self {
        PtySize {
            cols: value.cols,
            rows: value.rows,
            pixel_width: value.pixel_width,
            pixel_height: value.pixel_height,
        }
    }
}

impl From<PtySize> for TermSize {
    fn from(value: PtySize) -> Self {
        Self {
            cols: value.cols,
            rows: value.rows,
            pixel_width: value.pixel_width,
            pixel_height: value.pixel_height,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{TermSize, MIN_COLS, MIN_ROWS};

    #[test]
    fn clamps_degenerate_sizes() {
        let s = TermSize::new(0, 0).clamp();
        assert_eq!(s.cols, MIN_COLS);
        assert_eq!(s.rows, MIN_ROWS);

        let s = TermSize::new(1, 50).clamp();
        assert_eq!(s.cols, MIN_COLS);
        assert_eq!(s.rows, 50);
    }

    #[test]
    fn same_cells_ignores_pixels() {
        let a = TermSize::with_pixels(80, 24, 10, 20);
        let b = TermSize::with_pixels(80, 24, 0, 0);
        assert!(a.same_cells(&b));
        assert!(!a.same_cells(&TermSize::new(80, 25)));
    }
}
