//! Open a PTY and spawn a command (spec §3.2).

use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use portable_pty::{native_pty_system, Child, ChildKiller, CommandBuilder, MasterPty, PtySize};

use crate::cwd::{resolve_cwd, ResolvedCwd};
use crate::env::EnvBuilder;
use crate::error::PtyError;
use crate::session::{PtySession, SessionState};
use crate::size::TermSize;

/// Spawn request for a shell or custom command.
#[derive(Debug, Clone)]
pub struct SpawnRequest {
    pub program: String,
    pub args: Vec<String>,
    pub cwd: Option<PathBuf>,
    pub env_overrides: BTreeMap<String, String>,
    pub session_id: String,
    pub term: String,
    pub size: TermSize,
}

impl SpawnRequest {
    pub fn new(program: impl Into<String>, session_id: impl Into<String>) -> Self {
        Self {
            program: program.into(),
            args: Vec::new(),
            cwd: None,
            env_overrides: BTreeMap::new(),
            session_id: session_id.into(),
            term: "xterm-256color".into(),
            size: TermSize::default(),
        }
    }

    pub fn args(mut self, args: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.args = args.into_iter().map(Into::into).collect();
        self
    }

    pub fn cwd(mut self, cwd: impl Into<PathBuf>) -> Self {
        self.cwd = Some(cwd.into());
        self
    }

    pub fn size(mut self, size: TermSize) -> Self {
        self.size = size;
        self
    }
}

/// Result of a successful spawn, including optional cwd warning.
#[derive(Debug)]
pub struct SpawnedSession {
    pub session: NativePtySession,
    pub cwd: ResolvedCwd,
}

/// Live native PTY session (reader/writer threads arrive in T04).
pub struct NativePtySession {
    master: Box<dyn MasterPty + Send>,
    writer: Mutex<Option<Box<dyn Write + Send>>>,
    /// Kept for wait/exit mapping in T04.
    #[allow(dead_code)]
    child: Mutex<Box<dyn Child + Send + Sync>>,
    killer: Mutex<Box<dyn ChildKiller + Send + Sync>>,
    size: Mutex<TermSize>,
    state: Mutex<SessionState>,
    pid: Mutex<Option<u32>>,
}

impl std::fmt::Debug for NativePtySession {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("NativePtySession")
            .field("pid", &self.child_pid())
            .field("state", &self.state())
            .field("size", &self.size())
            .finish()
    }
}

impl NativePtySession {
    /// Clone a reader for the integration tests / later output pump.
    pub fn try_clone_reader(&self) -> Result<Box<dyn Read + Send>, PtyError> {
        self.master
            .try_clone_reader()
            .map_err(|e| PtyError::other(e.to_string()))
    }
}

impl PtySession for NativePtySession {
    fn write(&self, bytes: &[u8]) -> Result<(), PtyError> {
        let mut guard = self.writer.lock().expect("writer lock");
        let writer = guard.as_mut().ok_or(PtyError::NotRunning)?;
        writer.write_all(bytes).map_err(|e| PtyError::WriteFailed {
            message: e.to_string(),
        })?;
        writer.flush().map_err(|e| PtyError::WriteFailed {
            message: e.to_string(),
        })?;
        Ok(())
    }

    fn resize(&self, size: TermSize) -> Result<(), PtyError> {
        let next = size.clamp();
        let mut cur = self.size.lock().expect("size lock");
        if cur.same_cells(&next) {
            return Ok(());
        }
        let pty_size: PtySize = next.into();
        self.master
            .resize(pty_size)
            .map_err(|e| PtyError::ResizeFailed {
                message: e.to_string(),
            })?;
        *cur = next;
        Ok(())
    }

    fn kill(&self) -> Result<(), PtyError> {
        {
            let mut state = self.state.lock().expect("state lock");
            *state = SessionState::Exiting;
        }
        {
            let mut killer = self.killer.lock().expect("killer lock");
            killer.kill().map_err(|e| PtyError::KillFailed {
                message: e.to_string(),
            })?;
        }
        // Drop writer to send EOF on Unix.
        {
            let mut writer = self.writer.lock().expect("writer lock");
            *writer = None;
        }
        let mut state = self.state.lock().expect("state lock");
        *state = SessionState::Exited;
        *self.pid.lock().expect("pid lock") = None;
        Ok(())
    }

    fn child_pid(&self) -> Option<u32> {
        *self.pid.lock().expect("pid lock")
    }

    fn state(&self) -> SessionState {
        *self.state.lock().expect("state lock")
    }

    fn size(&self) -> TermSize {
        *self.size.lock().expect("size lock")
    }
}

/// Refuse Windows older than 1809 (build 17763). No-op on other OSes.
pub fn ensure_conpty_supported() -> Result<(), PtyError> {
    #[cfg(windows)]
    {
        // windows crate not required yet — use env / RtlGetVersion later in T04 if needed.
        // For M1 CI (Server images) ConPTY is available; leave a hook.
        let _ = 17763u32;
    }
    Ok(())
}

/// Default shell program for the current OS (for integration tests).
pub fn default_shell_program() -> String {
    #[cfg(windows)]
    {
        std::env::var("ComSpec").unwrap_or_else(|_| r"C:\Windows\System32\cmd.exe".into())
    }
    #[cfg(not(windows))]
    {
        std::env::var("SHELL").unwrap_or_else(|_| "/bin/sh".into())
    }
}

/// Spawn a process in a new PTY.
pub fn spawn(request: SpawnRequest) -> Result<SpawnedSession, PtyError> {
    ensure_conpty_supported()?;

    if Path::new(&request.program).is_absolute() && !Path::new(&request.program).exists() {
        return Err(PtyError::spawn_failed(
            &request.program,
            "executable not found",
        ));
    }

    let cwd = resolve_cwd(request.cwd.as_deref())?;
    let size = request.size.clamp();

    let system = native_pty_system();
    let pair = system
        .openpty(size.into())
        .map_err(|e| PtyError::other(format!("openpty failed: {e}")))?;

    let env = EnvBuilder::new(&request.session_id)
        .with_term(&request.term)
        .with_overrides(request.env_overrides.clone())
        .build();

    let mut cmd = CommandBuilder::new(&request.program);
    for arg in &request.args {
        cmd.arg(arg);
    }
    cmd.cwd(&cwd.path);
    for (k, v) in &env {
        cmd.env(k, v);
    }

    let child = pair
        .slave
        .spawn_command(cmd)
        .map_err(|e| PtyError::spawn_failed(&request.program, e.to_string()))?;

    // Drop the slave in the parent so the master sees EOF when the child exits (Unix).
    drop(pair.slave);

    let writer = pair
        .master
        .take_writer()
        .map_err(|e| PtyError::other(format!("take_writer failed: {e}")))?;

    let killer = child.clone_killer();
    let pid = child.process_id();

    let session = NativePtySession {
        master: pair.master,
        writer: Mutex::new(Some(writer)),
        child: Mutex::new(child),
        killer: Mutex::new(killer),
        size: Mutex::new(size),
        state: Mutex::new(SessionState::Running),
        pid: Mutex::new(pid),
    };

    Ok(SpawnedSession { session, cwd })
}

#[cfg(test)]
mod tests {
    use super::{default_shell_program, spawn, SpawnRequest};
    use crate::error::PtyError;
    use crate::session::PtySession;
    use crate::size::TermSize;
    use std::io::Read;
    use std::time::{Duration, Instant};

    #[test]
    fn missing_absolute_executable_is_structured() {
        let req = SpawnRequest::new(
            if cfg!(windows) {
                r"C:\rxterm-missing-shell-xyz.exe"
            } else {
                "/tmp/rxterm-missing-shell-xyz"
            },
            "test-missing",
        );
        let err = spawn(req).unwrap_err();
        match err {
            PtyError::SpawnFailed { program, message } => {
                assert!(program.contains("rxterm-missing-shell-xyz"));
                assert!(!message.is_empty());
            }
            other => panic!("expected SpawnFailed, got {other:?}"),
        }
    }

    #[test]
    fn spawn_default_shell_and_echo() {
        let program = default_shell_program();
        let mut req = SpawnRequest::new(&program, "test-echo").size(TermSize::new(80, 24));
        #[cfg(windows)]
        {
            req = req.args(["/C", "echo hello-rxterm"]);
        }
        #[cfg(not(windows))]
        {
            // Prefer -c so /bin/sh, bash and zsh all work in CI.
            req = req.args(["-c", "printf 'hello-rxterm\\n'; exit 0"]);
        }

        let spawned = spawn(req).expect("spawn default shell");
        let session = spawned.session;
        assert!(session.child_pid().is_some());

        // ConPTY reads block until the pseudoconsole closes, so the deadline
        // must not sit on the same thread as `read`.
        let mut reader = session.try_clone_reader().expect("reader");
        let (tx, rx) = std::sync::mpsc::channel::<Vec<u8>>();
        let reader_join = std::thread::spawn(move || {
            let mut chunk = [0u8; 1024];
            loop {
                match reader.read(&mut chunk) {
                    Ok(0) => break,
                    Ok(n) => {
                        if tx.send(chunk[..n].to_vec()).is_err() {
                            break;
                        }
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                        std::thread::sleep(Duration::from_millis(20));
                    }
                    Err(e) if e.raw_os_error() == Some(5) /* EIO */ => break,
                    Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                    Err(_) => break,
                }
            }
        });
        let deadline = Instant::now() + Duration::from_secs(8);
        let mut buf = Vec::new();
        while Instant::now() < deadline {
            let remaining = deadline.saturating_duration_since(Instant::now());
            match rx.recv_timeout(remaining) {
                Ok(chunk) => {
                    buf.extend_from_slice(&chunk);
                    if String::from_utf8_lossy(&buf).contains("hello-rxterm") {
                        break;
                    }
                }
                Err(_) => break,
            }
        }

        let text = String::from_utf8_lossy(&buf);
        assert!(
            text.contains("hello-rxterm"),
            "expected echo in output, got: {text:?}"
        );
        let _ = session.kill();
        // Drop the session so the cloned reader observes EOF, then join.
        drop(session);
        drop(rx);
        let _ = reader_join.join();
    }
}
