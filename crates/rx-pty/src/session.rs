//! `PtySession` trait — platform PTY operations behind a testable interface.

use crate::error::PtyError;
use crate::size::TermSize;

/// Lifecycle states for a PTY session (spec §3.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionState {
    Spawning,
    Running,
    Exiting,
    Exited,
    Closed,
    Failed,
}

/// Abstraction over a live PTY session.
///
/// Implementations: real `portable-pty` sessions (later tasks) and [`crate::fake::FakePty`] for tests.
pub trait PtySession: Send {
    fn write(&self, bytes: &[u8]) -> Result<(), PtyError>;
    fn resize(&self, size: TermSize) -> Result<(), PtyError>;
    fn kill(&self) -> Result<(), PtyError>;
    fn child_pid(&self) -> Option<u32>;
    fn state(&self) -> SessionState;
    fn size(&self) -> TermSize;
}
