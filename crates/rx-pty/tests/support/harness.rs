//! Cross-platform PTY integration harness (compiled only with `--features qa-pty-api`).
//!
//! Contract this harness codes against (rx-pty T02-T04 branches, m1-spec §3):
//! - `rx_pty::spawn(SpawnRequest) -> Result<SpawnedSession { session, cwd }, PtyError>`
//! - `SpawnRequest::new(program, session_id).args(..).cwd(..).size(TermSize)`
//! - `NativePtySession: PtySession { write, resize, kill, child_pid, state, size }`
//! - `NativePtySession::output_rx() -> &Receiver<OutputEvent>` with
//!   `OutputEvent::Data(OutputChunk { bytes, .. })` and `OutputEvent::Exit(SessionExit { exit_code, signal, success })`
//! - `NativePtySession::shutdown(Duration)`
//! - `TermSize::new(cols, rows)`, `TermSize::clamp()`, `MIN_COLS = 2`, `MIN_ROWS = 1`

#![allow(dead_code)]

use std::sync::mpsc::RecvTimeoutError;
use std::time::{Duration, Instant};

use rx_pty::io::OutputEvent;
use rx_pty::session::PtySession;
use rx_pty::spawn::{spawn, NativePtySession, SpawnRequest};
use rx_pty::TermSize;

/// A shell flavour with the syntax differences the harness needs.
#[derive(Clone, Debug)]
pub struct Shell {
    pub name: &'static str,
    pub program: String,
    kind: ShellKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ShellKind {
    Posix,
    Cmd,
    PowerShell,
}

fn on_path(exe: &str) -> Option<String> {
    let path = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path) {
        let candidate = dir.join(exe);
        if candidate.is_file() {
            return Some(candidate.to_string_lossy().into_owned());
        }
    }
    None
}

impl Shell {
    /// Interactive shells available on this OS, in preference order.
    pub fn available() -> Vec<Shell> {
        let mut shells = Vec::new();
        if cfg!(windows) {
            let cmd = std::env::var("ComSpec")
                .unwrap_or_else(|_| r"C:\Windows\System32\cmd.exe".to_string());
            shells.push(Shell {
                name: "cmd",
                program: cmd,
                kind: ShellKind::Cmd,
            });
            if let Some(p) = on_path("pwsh.exe") {
                shells.push(Shell {
                    name: "pwsh",
                    program: p,
                    kind: ShellKind::PowerShell,
                });
            }
            let ps51 = r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe";
            if std::path::Path::new(ps51).is_file() {
                shells.push(Shell {
                    name: "powershell",
                    program: ps51.into(),
                    kind: ShellKind::PowerShell,
                });
            }
        } else {
            if std::path::Path::new("/bin/sh").is_file() {
                shells.push(Shell {
                    name: "sh",
                    program: "/bin/sh".into(),
                    kind: ShellKind::Posix,
                });
            }
            for (name, p) in [("bash", "/bin/bash"), ("zsh", "/bin/zsh")] {
                if std::path::Path::new(p).is_file() {
                    shells.push(Shell {
                        name,
                        program: p.into(),
                        kind: ShellKind::Posix,
                    });
                }
            }
        }
        shells
    }

    pub fn primary() -> Shell {
        Self::available()
            .into_iter()
            .next()
            .expect("a shell is available")
    }

    /// Arguments that start the shell interactively without prompts/profiles noise.
    fn interactive_args(&self) -> Vec<String> {
        match self.kind {
            ShellKind::Posix => vec![],
            ShellKind::Cmd => vec!["/Q".into(), "/K".into(), "prompt $S".into()],
            ShellKind::PowerShell => vec!["-NoLogo".into(), "-NoProfile".into(), "-NoExit".into()],
        }
    }

    fn eol(&self) -> &'static [u8] {
        if cfg!(windows) {
            b"\r"
        } else {
            b"\n"
        }
    }

    /// Command that prints `RXMARK_<tag>` without the typed text containing it.
    pub fn print_marker(&self, tag: &str) -> Vec<u8> {
        let cmd = match self.kind {
            ShellKind::Posix => format!("printf 'RXMARK_%s\\n' {tag}"),
            ShellKind::Cmd => format!("echo RXMARK^_{tag}"),
            ShellKind::PowerShell => format!("Write-Output ('RXMARK' + '_' + '{tag}')"),
        };
        [cmd.as_bytes(), self.eol()].concat()
    }

    pub fn marker(tag: &str) -> String {
        format!("RXMARK_{tag}")
    }

    /// Command that exits the shell with `code`.
    pub fn exit_with(&self, code: i32) -> Vec<u8> {
        [format!("exit {code}").as_bytes(), self.eol()].concat()
    }

    /// Command that prints the terminal size as `RXSIZE_<rows>_<cols>`.
    pub fn print_size(&self) -> Vec<u8> {
        let cmd = match self.kind {
            ShellKind::Posix => "set -- $(stty size); printf 'RXSIZE_%s_%s\\n' \"$1\" \"$2\"".to_string(),
            ShellKind::Cmd | ShellKind::PowerShell => {
                "$s=$Host.UI.RawUI.WindowSize; Write-Output ('RXSIZE' + '_' + $s.Height + '_' + $s.Width)".to_string()
            }
        };
        [cmd.as_bytes(), self.eol()].concat()
    }

    /// True when print_size works in this shell (cmd.exe has no size query).
    pub fn supports_size_query(&self) -> bool {
        self.kind != ShellKind::Cmd
    }

    /// Command that starts a long-running child process.
    pub fn long_running(&self) -> Vec<u8> {
        let cmd = match self.kind {
            ShellKind::Posix => "sleep 60",
            ShellKind::Cmd => "ping -n 60 127.0.0.1 >NUL",
            ShellKind::PowerShell => "Start-Sleep -Seconds 60",
        };
        [cmd.as_bytes(), self.eol()].concat()
    }

    pub fn spawn_interactive(&self, size: TermSize) -> NativePtySession {
        let req = SpawnRequest::new(&self.program, format!("qa-{}", self.name))
            .args(self.interactive_args())
            .size(size);
        spawn(req)
            .unwrap_or_else(|e| panic!("spawn {}: {e}", self.name))
            .session
    }
}

/// Accumulated output of a session.
#[derive(Default, Debug)]
pub struct Output {
    pub bytes: Vec<u8>,
    pub exit: Option<rx_pty::exit::SessionExit>,
}

impl Output {
    pub fn text(&self) -> String {
        String::from_utf8_lossy(&self.bytes).into_owned()
    }

    pub fn count(&self, needle: &str) -> usize {
        self.text().matches(needle).count()
    }
}

/// Read events until `pred` is true or timeout. Returns whether pred matched.
pub fn read_until(
    session: &NativePtySession,
    out: &mut Output,
    timeout: Duration,
    pred: impl Fn(&Output) -> bool,
) -> bool {
    let deadline = Instant::now() + timeout;
    loop {
        if pred(out) {
            return true;
        }
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return pred(out);
        }
        match session.output_rx().recv_timeout(remaining) {
            Ok(OutputEvent::Data(chunk)) => out.bytes.extend_from_slice(&chunk.bytes),
            Ok(OutputEvent::Exit(exit)) => {
                out.exit = Some(exit);
                return pred(out);
            }
            Err(RecvTimeoutError::Timeout) | Err(RecvTimeoutError::Disconnected) => {
                return pred(out)
            }
        }
    }
}

/// Write a marker command and wait until the marker appears in output.
/// The command text is built so the echo of the typed command does not contain
/// the marker, but the check tolerates an echo by requiring the marker to
/// appear; callers that need exact counts should use `print_marker`.
pub fn write_and_wait_marker(
    session: &NativePtySession,
    shell: &Shell,
    out: &mut Output,
    tag: &str,
) -> bool {
    session
        .write(&shell.print_marker(tag))
        .expect("write marker command");
    let marker = Shell::marker(tag);
    read_until(session, out, Duration::from_secs(15), |o| {
        o.count(&marker) >= 1
    })
}

/// Drain until exit or timeout.
pub fn wait_exit(session: &NativePtySession, out: &mut Output, timeout: Duration) -> bool {
    read_until(session, out, timeout, |o| o.exit.is_some())
}

/// Count open file descriptors / handles of this process.
pub fn open_handle_count() -> Option<usize> {
    #[cfg(target_os = "linux")]
    {
        std::fs::read_dir("/proc/self/fd").ok().map(|d| d.count())
    }
    #[cfg(target_os = "macos")]
    {
        std::fs::read_dir("/dev/fd").ok().map(|d| d.count())
    }
    #[cfg(windows)]
    {
        None
    }
}

/// Count threads of this process (Linux).
pub fn thread_count() -> Option<usize> {
    #[cfg(target_os = "linux")]
    {
        std::fs::read_dir("/proc/self/task").ok().map(|d| d.count())
    }
    #[cfg(not(target_os = "linux"))]
    {
        None
    }
}

/// True if a process id still exists.
pub fn pid_alive(pid: u32) -> bool {
    #[cfg(target_os = "linux")]
    {
        std::path::Path::new(&format!("/proc/{pid}")).exists()
    }
    #[cfg(all(unix, not(target_os = "linux")))]
    {
        std::process::Command::new("kill")
            .args(["-0", &pid.to_string()])
            .stderr(std::process::Stdio::null())
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
    }
    #[cfg(windows)]
    {
        std::process::Command::new("tasklist")
            .args(["/FI", &format!("PID eq {pid}"), "/NH"])
            .output()
            .map(|o| String::from_utf8_lossy(&o.stdout).contains(&pid.to_string()))
            .unwrap_or(false)
    }
}

/// Direct children of `pid` (Unix via pgrep, Windows via tasklist is not used).
pub fn child_pids(pid: u32) -> Vec<u32> {
    #[cfg(unix)]
    {
        std::process::Command::new("pgrep")
            .args(["-P", &pid.to_string()])
            .output()
            .map(|o| {
                String::from_utf8_lossy(&o.stdout)
                    .lines()
                    .filter_map(|l| l.trim().parse().ok())
                    .collect()
            })
            .unwrap_or_default()
    }
    #[cfg(windows)]
    {
        let _ = pid;
        Vec::new()
    }
}
