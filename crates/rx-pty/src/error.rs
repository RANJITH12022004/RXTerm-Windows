//! PTY error types for RXTerm.

use std::fmt;

/// Errors from PTY open, spawn, I/O, resize or shutdown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PtyError {
    /// Requested size was invalid before clamping could apply.
    InvalidSize { cols: u16, rows: u16 },
    /// Working directory missing or not a directory (after fallback failed).
    BadCwd { path: String },
    /// Executable missing or not runnable.
    SpawnFailed { program: String, message: String },
    /// Write to the PTY master failed.
    WriteFailed { message: String },
    /// Resize failed.
    ResizeFailed { message: String },
    /// Kill / shutdown failed.
    KillFailed { message: String },
    /// Session is already closed or not running.
    NotRunning,
    /// Catch-all for platform or dependency errors.
    Other { message: String },
}

impl PtyError {
    pub fn other(message: impl Into<String>) -> Self {
        Self::Other {
            message: message.into(),
        }
    }

    pub fn spawn_failed(program: impl Into<String>, message: impl Into<String>) -> Self {
        Self::SpawnFailed {
            program: program.into(),
            message: message.into(),
        }
    }
}

impl fmt::Display for PtyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSize { cols, rows } => {
                write!(f, "invalid PTY size {cols}x{rows}")
            }
            Self::BadCwd { path } => write!(f, "bad working directory: {path}"),
            Self::SpawnFailed { program, message } => {
                write!(f, "failed to spawn {program}: {message}")
            }
            Self::WriteFailed { message } => write!(f, "PTY write failed: {message}"),
            Self::ResizeFailed { message } => write!(f, "PTY resize failed: {message}"),
            Self::KillFailed { message } => write!(f, "PTY kill failed: {message}"),
            Self::NotRunning => write!(f, "PTY session is not running"),
            Self::Other { message } => write!(f, "{message}"),
        }
    }
}

impl std::error::Error for PtyError {}

impl From<std::io::Error> for PtyError {
    fn from(err: std::io::Error) -> Self {
        Self::other(err.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::PtyError;

    #[test]
    fn display_maps_variants() {
        let e = PtyError::InvalidSize { cols: 0, rows: 1 };
        assert!(e.to_string().contains("0x1"));
        let e = PtyError::spawn_failed("pwsh", "not found");
        assert!(e.to_string().contains("pwsh"));
        assert!(e.to_string().contains("not found"));
    }

    #[test]
    fn from_io_error() {
        let e: PtyError = std::io::Error::other("boom").into();
        assert!(matches!(e, PtyError::Other { .. }));
    }
}
