//! In-memory fake PTY for unit tests.

use std::sync::{Arc, Mutex};

use crate::error::PtyError;
use crate::session::{PtySession, SessionState};
use crate::size::TermSize;

#[derive(Debug)]
struct FakeInner {
    state: SessionState,
    size: TermSize,
    written: Vec<u8>,
    pid: Option<u32>,
    kill_count: u32,
}

/// Fake [`PtySession`] that records writes and resizes.
#[derive(Debug, Clone)]
pub struct FakePty {
    inner: Arc<Mutex<FakeInner>>,
}

impl FakePty {
    pub fn new(size: TermSize) -> Self {
        Self {
            inner: Arc::new(Mutex::new(FakeInner {
                state: SessionState::Running,
                size: size.clamp(),
                written: Vec::new(),
                pid: Some(42),
                kill_count: 0,
            })),
        }
    }

    pub fn written(&self) -> Vec<u8> {
        self.inner.lock().expect("fake pty lock").written.clone()
    }

    pub fn kill_count(&self) -> u32 {
        self.inner.lock().expect("fake pty lock").kill_count
    }

    pub fn set_state(&self, state: SessionState) {
        self.inner.lock().expect("fake pty lock").state = state;
    }
}

impl Default for FakePty {
    fn default() -> Self {
        Self::new(TermSize::default())
    }
}

impl PtySession for FakePty {
    fn write(&self, bytes: &[u8]) -> Result<(), PtyError> {
        let mut guard = self.inner.lock().expect("fake pty lock");
        if !matches!(guard.state, SessionState::Running | SessionState::Spawning) {
            return Err(PtyError::NotRunning);
        }
        guard.written.extend_from_slice(bytes);
        Ok(())
    }

    fn resize(&self, size: TermSize) -> Result<(), PtyError> {
        let mut guard = self.inner.lock().expect("fake pty lock");
        if matches!(
            guard.state,
            SessionState::Closed | SessionState::Failed | SessionState::Exited
        ) {
            return Err(PtyError::NotRunning);
        }
        let next = size.clamp();
        if guard.size.same_cells(&next) {
            return Ok(());
        }
        guard.size = next;
        Ok(())
    }

    fn kill(&self) -> Result<(), PtyError> {
        let mut guard = self.inner.lock().expect("fake pty lock");
        guard.kill_count += 1;
        guard.state = SessionState::Exited;
        guard.pid = None;
        Ok(())
    }

    fn child_pid(&self) -> Option<u32> {
        self.inner.lock().expect("fake pty lock").pid
    }

    fn state(&self) -> SessionState {
        self.inner.lock().expect("fake pty lock").state
    }

    fn size(&self) -> TermSize {
        self.inner.lock().expect("fake pty lock").size
    }
}

#[cfg(test)]
mod tests {
    use super::FakePty;
    use crate::session::{PtySession, SessionState};
    use crate::size::{TermSize, MIN_COLS};

    #[test]
    fn write_and_resize() {
        let pty = FakePty::new(TermSize::new(80, 24));
        pty.write(b"hello").unwrap();
        assert_eq!(pty.written(), b"hello");

        pty.resize(TermSize::new(0, 10)).unwrap();
        assert_eq!(pty.size().cols, MIN_COLS);
        assert_eq!(pty.size().rows, 10);
    }

    #[test]
    fn kill_clears_pid() {
        let pty = FakePty::default();
        assert_eq!(pty.child_pid(), Some(42));
        pty.kill().unwrap();
        assert_eq!(pty.state(), SessionState::Exited);
        assert_eq!(pty.child_pid(), None);
        assert_eq!(pty.kill_count(), 1);
    }

    #[test]
    fn write_after_exit_fails() {
        let pty = FakePty::default();
        pty.kill().unwrap();
        assert!(matches!(
            pty.write(b"x"),
            Err(crate::error::PtyError::NotRunning)
        ));
    }
}
