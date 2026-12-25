//! rx-pty — PTY abstraction for RXTerm.
//!
//! Wraps `portable-pty` 0.9 behind [`PtySession`] so tests can use [`fake::FakePty`]
//! and later milestones can add platforms without changing callers.
//!
//! **Note:** `portable-pty` 0.9 exposes [`portable_pty::ChildKiller::clone_killer`],
//! so the kill handle can live apart from the wait thread.
//!
//! Headless VT / `VtView` lives in `rx-vt-api` (separate ownership) and is **not**
//! defined here; M2 implements that trait on the real VT model.

pub mod conpty;
pub mod cwd;
pub mod env;
pub mod error;
pub mod exit;
pub mod fake;
pub mod io;
pub mod platform;
pub mod session;
pub mod shutdown;
pub mod size;
pub mod spawn;

pub use conpty::{
    detect_conpty_source, log_conpty_source, ConptySource, CONPTY_PACKAGE_ID,
    CONPTY_PACKAGE_VERSION,
};

pub use cwd::{resolve_cwd, ResolvedCwd};
pub use env::EnvBuilder;
pub use error::PtyError;
pub use exit::SessionExit;
pub use fake::FakePty;
pub use io::{OutputChunk, OutputEvent, OutputFanout, OutputTap, WriterQueue};
pub use session::{PtySession, SessionState};
pub use size::{TermSize, MIN_COLS, MIN_ROWS};
pub use spawn::{
    default_shell_program, ensure_conpty_supported, spawn, NativePtySession, SpawnRequest,
    SpawnedSession,
};

use portable_pty::native_pty_system;

/// Placeholder identity for smoke tests.
pub fn crate_name() -> &'static str {
    "rx-pty"
}

/// Construct the native PTY system once to prove the dependency links.
pub fn native_pty_system_ok() -> bool {
    let _system = native_pty_system();
    true
}

#[cfg(test)]
mod tests {
    use super::{crate_name, native_pty_system_ok, FakePty, PtySession, TermSize};

    #[test]
    fn stub_name_matches() {
        assert_eq!(crate_name(), "rx-pty");
    }

    #[test]
    fn native_pty_system_constructs() {
        assert!(native_pty_system_ok());
    }

    #[test]
    fn fake_pty_is_usable_as_trait_object() {
        let pty: Box<dyn PtySession> = Box::new(FakePty::new(TermSize::new(40, 12)));
        pty.write(b"ok").unwrap();
        assert_eq!(pty.size().cols, 40);
    }
}
