//! PTY echo round-trip latency bench (harness = false).
//!
//! Measures time from writing one byte to a shell in raw-ish echo mode until
//! the echoed byte is read back through rx-pty. Reports p50/p95/p99 and
//! compares p95 with the release gate (30 ms) and the stretch goal (16 ms).
//! This is the core-side part of keystroke-to-paint only; the UI render path
//! is measured separately in e2e.
//!
//! Compiled only with `--features qa-pty-api` (rx-pty is an M0 stub on v2):
//!   cargo bench -p rx-pty --features qa-pty-api --bench pty_echo_latency

#[cfg(not(feature = "qa-pty-api"))]
fn main() {
    eprintln!(
        "pty_echo_latency: skipped; rx-pty API not on v2 yet. Run with --features qa-pty-api once T02-T04 land."
    );
}

#[cfg(feature = "qa-pty-api")]
fn main() {
    imp::run();
}

#[cfg(feature = "qa-pty-api")]
mod imp {
    use std::time::{Duration, Instant};

    use rx_pty::io::OutputEvent;
    use rx_pty::session::PtySession;
    use rx_pty::spawn::{spawn, SpawnRequest};
    use rx_pty::TermSize;

    const GATE_P95_MS: f64 = 30.0;
    const STRETCH_P95_MS: f64 = 16.0;
    const SAMPLES: usize = 200;

    fn pct(sorted: &[f64], p: f64) -> f64 {
        if sorted.is_empty() {
            return f64::NAN;
        }
        let idx = ((sorted.len() as f64 - 1.0) * p).round() as usize;
        sorted[idx]
    }

    pub fn run() {
        let program = if cfg!(windows) {
            std::env::var("ComSpec").unwrap_or_else(|_| "cmd.exe".into())
        } else {
            "/bin/cat".to_string()
        };
        let req = SpawnRequest::new(&program, "bench-echo").size(TermSize::new(80, 24));
        let session = spawn(req).expect("spawn").session;
        let mut samples = Vec::with_capacity(SAMPLES);
        for i in 0..SAMPLES + 20 {
            let byte = [b'a' + (i % 26) as u8];
            let start = Instant::now();
            session.write(&byte).expect("write");
            loop {
                match session.output_rx().recv_timeout(Duration::from_secs(2)) {
                    Ok(OutputEvent::Data(chunk)) if chunk.bytes.contains(&byte[0]) => break,
                    Ok(OutputEvent::Data(_)) => continue,
                    _ => break,
                }
            }
            if i >= 20 {
                samples.push(start.elapsed().as_secs_f64() * 1000.0);
            }
        }
        let _ = session.kill();
        samples.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let (p50, p95, p99) = (
            pct(&samples, 0.50),
            pct(&samples, 0.95),
            pct(&samples, 0.99),
        );
        println!(
            "pty_echo_latency samples={} p50={p50:.3}ms p95={p95:.3}ms p99={p99:.3}ms",
            samples.len()
        );
        println!(
            "gate p95 < {GATE_P95_MS} ms: {} | stretch p95 < {STRETCH_P95_MS} ms: {}",
            if p95 < GATE_P95_MS { "PASS" } else { "FAIL" },
            if p95 < STRETCH_P95_MS {
                "met"
            } else {
                "not met (non-blocking)"
            }
        );
    }
}
