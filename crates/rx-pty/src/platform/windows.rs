//! Windows process-tree helpers.
//!
//! `portable-pty` does not assign Job Objects. Full Job Object assignment at
//! spawn lands with deeper Windows work; for T04 we document the hook and rely
//! on `TerminateProcess` via `ChildKiller` plus ConPTY close. Acceptance W8
//! will drive a follow-up if orphans remain.

/// Placeholder for Job Object `KILL_ON_JOB_CLOSE` tree kill.
pub fn force_kill_tree_best_effort() {
    // Intentionally empty until Job Object wiring is added at spawn time.
}
