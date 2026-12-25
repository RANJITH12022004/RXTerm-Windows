//! VT parser throughput bench (criterion, harness = false).
//!
//! Today it measures the QA reference VT model (tests/support/vtref.rs) on a
//! mixed-output corpus, as a baseline for the harness itself. Once rx-vt has a
//! headless model, add it as a second benchmark group here.
//!
//!   cargo bench -p rx-vt --bench vt_throughput

#[path = "../tests/support/vtref.rs"]
mod vtref;

use criterion::{criterion_group, criterion_main, Criterion, Throughput};
use vtref::RefVt;

/// Mixed corpus: plain lines, CRLF, SGR colours, cursor moves, progress
/// redraws, OSC 133/7 marks, UTF-8 and wide chars.
fn mixed_corpus(target: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(target + 4096);
    let mut i = 0u32;
    while out.len() < target {
        out.extend_from_slice(
            b"\x1b]133;A\x07\x1b[1;32muser@host\x1b[0m:\x1b[34m~/projects/api\x1b[0m$ \x1b]133;B\x07cargo build\r\n\x1b]133;C\x07",
        );
        for j in 0..40 {
            out.extend_from_slice(
                format!(
                    "\x1b[36m[{i:05}:{j:02}]\x1b[0m Compiling crate_{j} v0.{j}.1 with some longer text to fill the line\r\n"
                )
                .as_bytes(),
            );
        }
        out.extend_from_slice(
            b"progress [####      ] 40%\rprogress [########  ] 80%\rprogress [##########] 100%\r\n",
        );
        out.extend_from_slice("utf8: café € 漢字 😀\r\n".as_bytes());
        out.extend_from_slice(b"\x1b[2;5H\x1b[K\x1b[s\x1b[10;1Hsaved\x1b[u");
        out.extend_from_slice(
            format!(
                "\x1b]133;D;{}\x07\x1b]7;file://host/home/user/projects/api\x07",
                i % 3
            )
            .as_bytes(),
        );
        i += 1;
    }
    out
}

fn bench_vt(c: &mut Criterion) {
    let corpus = mixed_corpus(4 * 1024 * 1024);
    let mut g = c.benchmark_group("vt_reference_model");
    g.throughput(Throughput::Bytes(corpus.len() as u64));
    g.sample_size(20);
    g.bench_function("mixed_corpus_4mib", |b| {
        b.iter(|| {
            let mut vt = RefVt::new(120, 40);
            for chunk in corpus.chunks(64 * 1024) {
                vt.feed(chunk);
            }
            vt.finish();
            criterion::black_box(vt.snapshot().lines.len())
        })
    });
    g.finish();
}

criterion_group!(benches, bench_vt);
criterion_main!(benches);
