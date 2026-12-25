//! Unix process helpers.

/// Best-effort tree cleanup. Closing the master already delivers SIGHUP to the
/// foreground group; ChildKiller handles the session leader.
pub fn force_kill_tree_best_effort() {}
