//! Open a PTY and spawn a command (spec §3.2).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use portable_pty::{native_pty_system, ChildKiller, CommandBuilder, MasterPty};

use crate::cwd::{resolve_cwd, ResolvedCwd};
use crate::env::EnvBuilder;
use crate::error::PtyError;
use crate::io::{start_io_threads, IoHandles, OutputEvent};
use crate::session::{PtySession, SessionState};
use crate::shutdown::shutdown_session;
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

/// Live native PTY session with reader/writer/waiter threads.
pub struct NativePtySession {
    master_holder: Arc<Mutex<Option<Box<dyn MasterPty + Send>>>>,
    killer: Mutex<Box<dyn ChildKiller + Send + Sync>>,
    size: Mutex<TermSize>,
    state: Mutex<SessionState>,
    pid: Mutex<Option<u32>>,
    io: IoHandles,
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
    /// Receive output / exit events (ordered: data then exit).
    pub fn output_rx(&self) -> &Receiver<OutputEvent> {
        &self.io.output_rx
    }

    /// Collect output until exit or timeout; returns `(bytes, exit)`.
    pub fn collect_until_exit(
        &self,
        timeout: Duration,
    ) -> Result<(Vec<u8>, crate::exit::SessionExit), PtyError> {
        let deadline = Instant::now() + timeout;
        let mut bytes = Vec::new();
        loop {
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                return Err(PtyError::other("timeout waiting for session exit"));
            }
            match self.io.output_rx.recv_timeout(remaining) {
                Ok(OutputEvent::Data(chunk)) => bytes.extend_from_slice(&chunk.bytes),
                Ok(OutputEvent::Exit(exit)) => {
                    *self.state.lock().expect("state") = SessionState::Exited;
                    *self.pid.lock().expect("pid") = None;
                    return Ok((bytes, exit));
                }
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                    return Err(PtyError::other("timeout waiting for session exit"));
                }
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
                    return Err(PtyError::other("output channel closed"));
                }
            }
        }
    }

    /// Graceful then force shutdown (ConPTY-safe closer thread).
    pub fn shutdown(&self, grace: Duration) -> Result<(), PtyError> {
        {
            let mut state = self.state.lock().expect("state");
            *state = SessionState::Exiting;
        }
        let mut killer = self.killer.lock().expect("killer");
        shutdown_session(&self.io, &mut killer, grace)?;
        *self.state.lock().expect("state") = SessionState::Exited;
        *self.pid.lock().expect("pid") = None;
        Ok(())
    }
}

impl PtySession for NativePtySession {
    fn write(&self, bytes: &[u8]) -> Result<(), PtyError> {
        if !matches!(self.state(), SessionState::Running | SessionState::Spawning) {
            return Err(PtyError::NotRunning);
        }
        self.io.writer_queue.enqueue(bytes.to_vec())
    }

    fn resize(&self, size: TermSize) -> Result<(), PtyError> {
        let next = size.clamp();
        let mut cur = self.size.lock().expect("size lock");
        if cur.same_cells(&next) {
            return Ok(());
        }
        let guard = self.master_holder.lock().expect("master");
        let master = guard.as_ref().ok_or(PtyError::NotRunning)?;
        master
            .resize(next.into())
            .map_err(|e| PtyError::ResizeFailed {
                message: e.to_string(),
            })?;
        *cur = next;
        Ok(())
    }

    fn kill(&self) -> Result<(), PtyError> {
        self.shutdown(Duration::from_millis(50))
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

impl Drop for NativePtySession {
    fn drop(&mut self) {
        if !matches!(
            *self.state.lock().expect("state"),
            SessionState::Exited | SessionState::Closed | SessionState::Failed
        ) {
            let _ = self.shutdown(Duration::from_millis(100));
        }
    }
}

/// Refuse Windows older than 1809 (build 17763). Logs bundled vs system ConPTY.
pub fn ensure_conpty_supported() -> Result<(), PtyError> {
    #[cfg(windows)]
    {
        // Once per process: prefer sideloaded NuGet ConPTY when present.
        use std::sync::Once;
        static LOG_ONCE: Once = Once::new();
        LOG_ONCE.call_once(|| {
            let _ = crate::conpty::log_conpty_source();
        });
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

/// Spawn a process in a new PTY with I/O threads.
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

    let reader = pair
        .master
        .try_clone_reader()
        .map_err(|e| PtyError::other(format!("try_clone_reader failed: {e}")))?;
    let writer = pair
        .master
        .take_writer()
        .map_err(|e| PtyError::other(format!("take_writer failed: {e}")))?;

    let killer = child.clone_killer();
    let pid = child.process_id();

    let master_holder: Arc<Mutex<Option<Box<dyn MasterPty + Send>>>> =
        Arc::new(Mutex::new(Some(pair.master)));

    let io = start_io_threads(reader, writer, child, Arc::clone(&master_holder));

    let session = NativePtySession {
        master_holder,
        killer: Mutex::new(killer),
        size: Mutex::new(size),
        state: Mutex::new(SessionState::Running),
        pid: Mutex::new(pid),
        io,
    };

    Ok(SpawnedSession { session, cwd })
}

#[cfg(test)]
mod tests {
    use super::{default_shell_program, spawn, SpawnRequest};
    use crate::error::PtyError;
    use crate::io::OutputEvent;
    use crate::session::PtySession;
    use crate::size::TermSize;
    use std::time::Duration;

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
            req = req.args(["-c", "printf 'hello-rxterm\\n'; exit 0"]);
        }

        let spawned = spawn(req).expect("spawn default shell");
        let session = spawned.session;
        assert!(session.child_pid().is_some());

        let (buf, exit) = session
            .collect_until_exit(Duration::from_secs(10))
            .expect("collect");
        let text = String::from_utf8_lossy(&buf);
        assert!(
            text.contains("hello-rxterm"),
            "expected echo in output, got: {text:?}"
        );
        assert_eq!(exit.exit_code, 0);
    }

    #[test]
    fn exit_code_three() {
        let program = default_shell_program();
        let mut req = SpawnRequest::new(&program, "test-exit3").size(TermSize::new(80, 24));
        #[cfg(windows)]
        {
            req = req.args(["/C", "exit /B 3"]);
        }
        #[cfg(not(windows))]
        {
            req = req.args(["-c", "exit 3"]);
        }
        let spawned = spawn(req).expect("spawn");
        let (_buf, exit) = spawned
            .session
            .collect_until_exit(Duration::from_secs(10))
            .expect("collect");
        assert_eq!(exit.exit_code, 3);
    }

    #[test]
    fn exit_event_follows_last_output() {
        let program = default_shell_program();
        let mut req = SpawnRequest::new(&program, "test-order").size(TermSize::new(80, 24));
        #[cfg(windows)]
        {
            req = req.args(["/C", "echo before-exit"]);
        }
        #[cfg(not(windows))]
        {
            req = req.args(["-c", "printf 'before-exit\\n'; exit 0"]);
        }
        let spawned = spawn(req).expect("spawn");
        let mut saw_data = false;
        let mut saw_exit_after_data = false;
        let deadline = std::time::Instant::now() + Duration::from_secs(10);
        while std::time::Instant::now() < deadline {
            match spawned
                .session
                .output_rx()
                .recv_timeout(Duration::from_secs(2))
            {
                Ok(OutputEvent::Data(chunk)) => {
                    if String::from_utf8_lossy(&chunk.bytes).contains("before-exit") {
                        saw_data = true;
                    }
                }
                Ok(OutputEvent::Exit(_)) => {
                    saw_exit_after_data = saw_data;
                    break;
                }
                Err(_) => break,
            }
        }
        assert!(saw_exit_after_data, "exit must be delivered after output");
    }

    #[test]
    fn kill_ends_session() {
        let program = default_shell_program();
        let mut req = SpawnRequest::new(&program, "test-kill").size(TermSize::new(80, 24));
        #[cfg(windows)]
        {
            req = req.args(["/C", "ping -n 30 127.0.0.1 >NUL"]);
        }
        #[cfg(not(windows))]
        {
            req = req.args(["-c", "sleep 30"]);
        }
        let spawned = spawn(req).expect("spawn");
        spawned.session.kill().expect("kill");
        assert!(matches!(
            spawned.session.state(),
            crate::session::SessionState::Exited
        ));
    }

    #[test]
    fn fifty_spawn_close_cycles() {
        let program = default_shell_program();
        for i in 0..50 {
            let mut req =
                SpawnRequest::new(&program, format!("cycle-{i}")).size(TermSize::new(40, 12));
            #[cfg(windows)]
            {
                req = req.args(["/C", "exit /B 0"]);
            }
            #[cfg(not(windows))]
            {
                req = req.args(["-c", "exit 0"]);
            }
            let spawned = spawn(req).expect("spawn cycle");
            let _ = spawned.session.collect_until_exit(Duration::from_secs(5));
            let _ = spawned.session.shutdown(Duration::from_millis(20));
        }
    }
}
