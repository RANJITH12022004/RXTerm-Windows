//! rx-pty integration tests with real shells.
//!
//! Compiled only with `--features qa-pty-api`, because rx-pty on v2 is an M0
//! stub. Enable once the T02-T04 rx-pty API lands:
//!   cargo test -p rx-pty --features qa-pty-api --test pty_integration
//!
//! Shells: cmd and PowerShell on Windows; sh, bash, zsh on Unix (whichever exist).

#[cfg(not(feature = "qa-pty-api"))]
#[test]
#[ignore = "rx-pty spawn/IO API not on v2 yet (M0 stub); run with --features qa-pty-api once T02-T04 land"]
fn pty_integration_pending() {}

#[cfg(feature = "qa-pty-api")]
#[path = "support/harness.rs"]
mod harness;

#[cfg(feature = "qa-pty-api")]
mod api {
    use std::time::Duration;

    use rx_pty::session::{PtySession, SessionState};
    use rx_pty::spawn::{spawn, SpawnRequest};
    use rx_pty::{TermSize, MIN_COLS, MIN_ROWS};

    use crate::harness::*;

    const T: Duration = Duration::from_secs(15);

    #[test]
    fn spawn_write_read_until_marker_for_each_shell() {
        for shell in Shell::available() {
            let session = shell.spawn_interactive(TermSize::new(80, 24));
            let mut out = Output::default();
            assert!(
                write_and_wait_marker(&session, &shell, &mut out, "hello"),
                "{}: marker not seen, output: {:?}",
                shell.name,
                out.text()
            );
            session.write(&shell.exit_with(0)).unwrap();
            let _ = wait_exit(&session, &mut out, T);
            let _ = session.shutdown(Duration::from_millis(500));
        }
    }

    #[test]
    fn exit_code_is_reported_for_each_shell() {
        for shell in Shell::available() {
            let session = shell.spawn_interactive(TermSize::new(80, 24));
            let mut out = Output::default();
            let _ = write_and_wait_marker(&session, &shell, &mut out, "ready");
            session.write(&shell.exit_with(3)).unwrap();
            assert!(
                wait_exit(&session, &mut out, T),
                "{}: no exit event",
                shell.name
            );
            let exit = out.exit.clone().unwrap();
            assert_eq!(exit.exit_code, 3, "{}: exit {:?}", shell.name, exit);
            assert!(!exit.success);
        }
    }

    #[test]
    fn exit_event_comes_after_last_output() {
        for shell in Shell::available() {
            let session = shell.spawn_interactive(TermSize::new(80, 24));
            let mut out = Output::default();
            let _ = write_and_wait_marker(&session, &shell, &mut out, "ready");
            let mut bytes = shell.print_marker("last");
            bytes.extend_from_slice(&shell.exit_with(0));
            session.write(&bytes).unwrap();
            assert!(wait_exit(&session, &mut out, T), "{}: no exit", shell.name);
            assert!(
                out.count(&Shell::marker("last")) >= 1,
                "{}: final output lost before exit event: {:?}",
                shell.name,
                out.text()
            );
        }
    }

    #[test]
    fn resize_is_visible_to_the_shell() {
        for shell in Shell::available() {
            if !shell.supports_size_query() {
                continue;
            }
            let session = shell.spawn_interactive(TermSize::new(80, 24));
            let mut out = Output::default();
            let _ = write_and_wait_marker(&session, &shell, &mut out, "ready");
            session.resize(TermSize::new(100, 40)).expect("resize");
            assert_eq!(session.size().cols, 100);
            assert_eq!(session.size().rows, 40);
            session.write(&shell.print_size()).unwrap();
            let ok = read_until(&session, &mut out, T, |o| {
                o.text().contains("RXSIZE_40_100")
            });
            assert!(ok, "{}: size not updated: {:?}", shell.name, out.text());
            let _ = session.shutdown(Duration::from_millis(500));
        }
    }

    #[test]
    fn resize_clamps_degenerate_sizes() {
        let shell = Shell::primary();
        let session = shell.spawn_interactive(TermSize::new(80, 24));
        session
            .resize(TermSize::new(0, 0))
            .expect("resize 0x0 must not fail");
        let s = session.size();
        assert!(
            s.cols >= MIN_COLS && s.rows >= MIN_ROWS,
            "clamped size {:?}",
            s
        );
        session.resize(TermSize::new(1, 0)).expect("resize 1x0");
        let s = session.size();
        assert!(
            s.cols >= MIN_COLS && s.rows >= MIN_ROWS,
            "clamped size {:?}",
            s
        );
        session
            .resize(TermSize::new(u16::MAX, u16::MAX))
            .expect("huge resize");
        let _ = session.shutdown(Duration::from_millis(500));
    }

    #[test]
    fn spawn_applies_clamped_initial_size() {
        let shell = Shell::primary();
        let session = shell.spawn_interactive(TermSize::new(0, 0));
        let s = session.size();
        assert!(
            s.cols >= MIN_COLS && s.rows >= MIN_ROWS,
            "initial size {:?}",
            s
        );
        let _ = session.shutdown(Duration::from_millis(500));
    }

    #[test]
    fn resize_storm_ends_at_final_size() {
        let shell = Shell::primary();
        let session = shell.spawn_interactive(TermSize::new(80, 24));
        for i in 0..500u16 {
            session
                .resize(TermSize::new(40 + i % 60, 10 + i % 30))
                .expect("resize");
        }
        session.resize(TermSize::new(90, 30)).expect("final resize");
        assert_eq!((session.size().cols, session.size().rows), (90, 30));
        let _ = session.shutdown(Duration::from_millis(500));
    }

    #[test]
    fn missing_executable_returns_structured_error() {
        let missing = if cfg!(windows) {
            r"C:\rxterm-qa-missing-shell.exe"
        } else {
            "/nonexistent/rxterm-qa-missing-shell"
        };
        let err = spawn(SpawnRequest::new(missing, "qa-missing")).unwrap_err();
        assert!(
            matches!(err, rx_pty::PtyError::SpawnFailed { .. }),
            "got {err:?}"
        );
    }

    #[test]
    fn shutdown_ends_shell_and_its_children() {
        let shell = Shell::primary();
        let session = shell.spawn_interactive(TermSize::new(80, 24));
        let mut out = Output::default();
        let _ = write_and_wait_marker(&session, &shell, &mut out, "ready");
        let pid = session.child_pid().expect("child pid");
        session.write(&shell.long_running()).unwrap();
        std::thread::sleep(Duration::from_millis(800));
        let children = child_pids(pid);
        session.shutdown(Duration::from_secs(2)).expect("shutdown");
        std::thread::sleep(Duration::from_millis(500));
        assert!(
            !pid_alive(pid),
            "shell pid {pid} still alive after shutdown"
        );
        for c in children {
            assert!(!pid_alive(c), "child pid {c} leaked after shutdown");
        }
        assert!(matches!(
            session.state(),
            SessionState::Exited | SessionState::Closed
        ));
    }

    #[test]
    fn drop_cleans_up_running_session() {
        let shell = Shell::primary();
        let pid;
        {
            let session = shell.spawn_interactive(TermSize::new(80, 24));
            pid = session.child_pid().expect("child pid");
        }
        std::thread::sleep(Duration::from_millis(500));
        assert!(!pid_alive(pid), "pid {pid} alive after session drop");
    }

    #[test]
    fn spawn_close_cycles_do_not_leak_handles_or_threads() {
        let shell = Shell::primary();
        let cycle = |i: usize| {
            let session = shell.spawn_interactive(TermSize::new(40, 12));
            let mut out = Output::default();
            let _ = write_and_wait_marker(&session, &shell, &mut out, &format!("c{i}"));
            session.write(&shell.exit_with(0)).unwrap();
            let _ = wait_exit(&session, &mut out, T);
            let _ = session.shutdown(Duration::from_millis(200));
        };
        for i in 0..3 {
            cycle(i);
        }
        let fd_before = open_handle_count();
        let th_before = thread_count();
        for i in 0..50 {
            cycle(i);
        }
        std::thread::sleep(Duration::from_millis(300));
        if let (Some(a), Some(b)) = (fd_before, open_handle_count()) {
            assert!(b <= a + 2, "fd/handle leak: before {a}, after {b}");
        }
        if let (Some(a), Some(b)) = (th_before, thread_count()) {
            assert!(b <= a + 2, "thread leak: before {a}, after {b}");
        }
    }

    #[test]
    fn large_paste_is_delivered_in_order() {
        let shell = Shell::primary();
        if cfg!(windows) {
            return; // ordering check uses a POSIX loop; Windows variant lands with profiles.
        }
        let session = shell.spawn_interactive(TermSize::new(200, 24));
        let mut out = Output::default();
        let _ = write_and_wait_marker(&session, &shell, &mut out, "ready");
        // 200 short lines; check first and last arrive.
        let mut paste = Vec::new();
        for i in 0..200 {
            paste.extend_from_slice(format!(": qa-line-{i}\n").as_bytes());
        }
        session.write(&paste).expect("paste");
        let ok = read_until(&session, &mut out, Duration::from_secs(30), |o| {
            o.text().contains("qa-line-199")
        });
        assert!(ok, "paste tail not seen");
        let text = out.text();
        let first = text.find("qa-line-0").unwrap();
        let last = text.find("qa-line-199").unwrap();
        assert!(first < last, "paste delivered out of order");
        let _ = session.shutdown(Duration::from_millis(500));
    }
}
