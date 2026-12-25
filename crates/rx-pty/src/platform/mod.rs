//! Platform-specific process helpers.

#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use windows::*;

#[cfg(unix)]
mod unix;
#[cfg(unix)]
pub use unix::*;

#[cfg(not(any(windows, unix)))]
pub fn force_kill_tree_best_effort() {}
