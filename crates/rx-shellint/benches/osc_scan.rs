//! OSC 133/633/7 scan throughput bench (criterion, harness = false).
//!
//! Uses a small QA scanner (below) that finds OSC sequences across chunk
//! boundaries, handles BEL and ST terminators, aborts and oversize payloads.
//! It is a baseline for the harness; point the bench at rx-shellint's parser
//! once M2 implements it.
//!
//!   cargo bench -p rx-shellint --bench osc_scan

use criterion::{criterion_group, criterion_main, Criterion, Throughput};

const OSC_MAX: usize = 64 * 1024;

#[derive(Debug, Default, PartialEq, Eq)]
struct ScanStats {
    osc133: u64,
    osc633: u64,
    osc7: u64,
    other: u64,
    aborted: u64,
    oversize: u64,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum St {
    Ground,
    Esc,
    Osc,
    OscEsc,
}

struct Scanner {
    st: St,
    payload: Vec<u8>,
    oversize: bool,
    stats: ScanStats,
}

impl Scanner {
    fn new() -> Self {
        Scanner {
            st: St::Ground,
            payload: Vec::new(),
            oversize: false,
            stats: ScanStats::default(),
        }
    }

    fn feed(&mut self, bytes: &[u8]) {
        for &b in bytes {
            match self.st {
                St::Ground => {
                    if b == 0x1b {
                        self.st = St::Esc;
                    } else if b == 0x9d {
                        self.begin();
                    }
                }
                St::Esc => {
                    self.st = if b == b']' {
                        self.begin();
                        St::Osc
                    } else if b == 0x1b {
                        St::Esc
                    } else {
                        St::Ground
                    };
                }
                St::Osc => match b {
                    0x07 | 0x9c => self.end(false),
                    0x1b => self.st = St::OscEsc,
                    0x18 | 0x1a => self.end(true),
                    _ => self.push(b),
                },
                St::OscEsc => {
                    if b == b'\\' {
                        self.end(false);
                    } else {
                        self.end(true);
                        self.st = if b == 0x1b { St::Esc } else { St::Ground };
                    }
                }
            }
        }
    }

    fn begin(&mut self) {
        self.st = St::Osc;
        self.payload.clear();
        self.oversize = false;
    }

    fn push(&mut self, b: u8) {
        if self.payload.len() < OSC_MAX {
            self.payload.push(b);
        } else {
            self.oversize = true;
        }
    }

    fn end(&mut self, aborted: bool) {
        if aborted {
            self.stats.aborted += 1;
        } else if self.payload.starts_with(b"133;") {
            self.stats.osc133 += 1;
        } else if self.payload.starts_with(b"633;") {
            self.stats.osc633 += 1;
        } else if self.payload.starts_with(b"7;") {
            self.stats.osc7 += 1;
        } else {
            self.stats.other += 1;
        }
        if self.oversize {
            self.stats.oversize += 1;
        }
        self.st = St::Ground;
    }
}

fn corpus(target: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(target + 4096);
    let mut i = 0u32;
    while out.len() < target {
        out.extend_from_slice(b"\x1b]133;A\x07$ \x1b]133;B\x1b\\ls -la\r\n\x1b]133;C\x07");
        for j in 0..30 {
            out.extend_from_slice(
                format!(
                    "-rw-r--r-- 1 user user {:>6} Dec 25 21:46 file_{i}_{j}.rs\r\n",
                    j * 97
                )
                .as_bytes(),
            );
        }
        out.extend_from_slice(
            format!("\x1b]133;D;{}\x07\x1b]7;file://host/srv/api\x1b\\", i % 2).as_bytes(),
        );
        out.extend_from_slice(b"\x1b]633;P;Cwd=/srv/api\x07\x1b]0;title\x07");
        i += 1;
    }
    out
}

fn bench_osc(c: &mut Criterion) {
    let data = corpus(4 * 1024 * 1024);
    let mut check = Scanner::new();
    check.feed(&data);
    assert!(check.stats.osc133 > 0 && check.stats.osc7 > 0);

    let mut g = c.benchmark_group("osc_scan_reference");
    g.throughput(Throughput::Bytes(data.len() as u64));
    g.sample_size(20);
    g.bench_function("osc_heavy_4mib_64k_chunks", |b| {
        b.iter(|| {
            let mut s = Scanner::new();
            for chunk in data.chunks(64 * 1024) {
                s.feed(chunk);
            }
            criterion::black_box(s.stats.osc133)
        })
    });
    g.bench_function("osc_heavy_4mib_1byte_chunks", |b| {
        b.iter(|| {
            let mut s = Scanner::new();
            for chunk in data.chunks(1) {
                s.feed(chunk);
            }
            criterion::black_box(s.stats.osc133)
        })
    });
    g.finish();
}

criterion_group!(benches, bench_osc);
criterion_main!(benches);
