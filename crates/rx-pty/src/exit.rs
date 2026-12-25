//! Exit status mapping (spec §3.6).

use portable_pty::ExitStatus as PtyExitStatus;

/// Process exit information delivered after the last output bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionExit {
    pub exit_code: u32,
    pub signal: Option<String>,
    pub success: bool,
}

impl SessionExit {
    pub fn from_portable(status: &PtyExitStatus) -> Self {
        Self {
            exit_code: status.exit_code(),
            signal: status.signal().map(str::to_string),
            success: status.success(),
        }
    }

    pub fn code(exit_code: u32) -> Self {
        Self {
            exit_code,
            signal: None,
            success: exit_code == 0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::SessionExit;
    use portable_pty::ExitStatus;

    #[test]
    fn maps_exit_code() {
        let status = ExitStatus::with_exit_code(3);
        let mapped = SessionExit::from_portable(&status);
        assert_eq!(mapped.exit_code, 3);
        assert!(!mapped.success);
        assert!(mapped.signal.is_none());
    }

    #[test]
    fn maps_signal_name() {
        let status = ExitStatus::with_signal("SIGTERM");
        let mapped = SessionExit::from_portable(&status);
        assert_eq!(mapped.signal.as_deref(), Some("SIGTERM"));
    }
}
