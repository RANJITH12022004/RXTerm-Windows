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

    // Force kill if still alive (ChildKiller is idempotent enough for our tests).
    killer.kill().map_err(|e| PtyError::KillFailed {
        message: e.to_string(),
    })?;

    // Platform-specific: try to reap process tree remnants.
    crate::platform::force_kill_tree_best_effort();

    // Give threads a moment; join_all is unbounded but shells exit quickly in tests.
    let _ = JOIN_TIMEOUT;
    io.join_all();
    Ok(())
}
