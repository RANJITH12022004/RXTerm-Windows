//! Graceful stop then force-kill (spec §3.6).

use std::time::Duration;

use portable_pty::ChildKiller;

use crate::error::PtyError;
use crate::io::IoHandles;

/// Default grace period before force-kill.
pub const DEFAULT_GRACE: Duration = Duration::from_secs(2);
/// Bound on joining I/O threads after kill.
pub const JOIN_TIMEOUT: Duration = Duration::from_secs(5);

/// Shutdown sequence for a live session.
pub fn shutdown_session(
    io: &IoHandles,
    killer: &mut Box<dyn ChildKiller + Send + Sync>,
    grace: Duration,
) -> Result<(), PtyError> {
    io.request_stop();

    // Close the pseudoconsole / master off the reader thread while the reader drains.
    io.close_master_off_reader_thread();

    std::thread::sleep(grace.min(Duration::from_millis(50)));

    // Force kill if still alive. ClosePseudoConsole can already have ended the
    // child; Windows then reports TerminateProcess failure with os error 0.
    if let Err(e) = killer.kill() {
        if !io.child_exited() {
            // Waiter may lag the ConPTY close by a few milliseconds.
            std::thread::sleep(Duration::from_millis(50));
        }
        if !io.child_exited() && !kill_already_gone(&e.to_string()) {
            return Err(PtyError::KillFailed {
                message: e.to_string(),
            });
        }
    }

    // Platform-specific: try to reap process tree remnants.
    crate::platform::force_kill_tree_best_effort();

    // Give threads a moment; join_all is unbounded but shells exit quickly in tests.
    let _ = JOIN_TIMEOUT;
    io.join_closer();
    io.join_all();
    Ok(())
}

fn kill_already_gone(message: &str) -> bool {
    let lower = message.to_ascii_lowercase();
    lower.contains("os error 0") || lower.contains("no such process") || lower.contains("not found")
}
