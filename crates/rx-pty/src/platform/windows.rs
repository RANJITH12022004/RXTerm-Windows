//! Windows process-tree helpers and ConPTY readiness.
//!
//! `portable-pty` does not assign Job Objects. Full Job Object assignment at
//! spawn lands with deeper Windows work; for T04 we document the hook and rely
//! on `TerminateProcess` via `ChildKiller` plus ConPTY close. Acceptance W8
//! will drive a follow-up if orphans remain.
//!
//! ConPTY: prefer the pinned NuGet sideload (`conpty.dll` + `OpenConsole.exe`)
//! next to the executable; `portable-pty` 0.9 loads it via `LoadLibrary` and
//! falls back to system `kernel32` ConPTY. See [`crate::conpty`].

use crate::conpty::{log_conpty_source, ConptySource};

/// Placeholder for Job Object `KILL_ON_JOB_CLOSE` tree kill.
pub fn force_kill_tree_best_effort() {
    // Intentionally empty until Job Object wiring is added at spawn time.
}

/// Log which ConPTY implementation will be used and return it.
pub fn ensure_conpty_logged() -> ConptySource {
    log_conpty_source()
}
