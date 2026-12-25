//! rx-pty — PTY abstraction for RXTerm.
//!
//! M1 depends on `portable-pty` 0.9. The `PtySession` trait and session I/O
//! land in subsequent tasks; this crate currently verifies the dependency
//! builds on Windows (ConPTY), Linux and macOS (openpty).

use portable_pty::native_pty_system;

/// Placeholder identity for smoke tests.
pub fn crate_name() -> &'static str {
    "rx-pty"
}

/// Construct the native PTY system once to prove the dependency links.
///
/// Opening a PTY and spawning a shell is covered by later integration tests.
pub fn native_pty_system_ok() -> bool {
    let _system = native_pty_system();
    true
}

#[cfg(test)]
mod tests {
    use super::{crate_name, native_pty_system_ok};

    #[test]
    fn stub_name_matches() {
        assert_eq!(crate_name(), "rx-pty");
    }

    #[test]
    fn native_pty_system_constructs() {
        assert!(native_pty_system_ok());
    }
}
