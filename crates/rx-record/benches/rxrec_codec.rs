//! .rxrec reference codec bench (harness = false): encode + verified read of a
//! recording built from the QA reference codec (tests/support/rxrec.rs).
//!
//!   cargo bench -p rx-record --bench rxrec_codec

#[path = "../tests/support/rxrec.rs"]
mod rxrec;

use criterion::{criterion_group, criterion_main, Criterion, Throughput};
use rxrec::*;

fn bench_rxrec(c: &mut Criterion) {
    let payload = vec![b'x'; 4096];
    let frames: Vec<Frame> = (0..2048)
        .map(|i| Frame {
            kind: ty::OUTPUT,
            flags: 0,
            t_us: i * 1000,
            payload: payload.clone(),
        })
        .collect();
    let encoded = encode_file(&sample_header(), "{}", &frames);
    let mut g = c.benchmark_group("rxrec_reference_codec");
    g.throughput(Throughput::Bytes(encoded.len() as u64));
    g.sample_size(20);
    g.bench_function("encode_8mib", |b| {
        b.iter(|| criterion::black_box(encode_file(&sample_header(), "{}", &frames).len()))
    });
    g.bench_function("read_verify_8mib", |b| {
        b.iter(|| criterion::black_box(read_file(&encoded).unwrap().frames.len()))
    });
    g.finish();
}

criterion_group!(benches, bench_rxrec);
criterion_main!(benches);
