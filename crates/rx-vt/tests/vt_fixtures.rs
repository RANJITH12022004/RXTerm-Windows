//! VT fixture tests: feed fixtures/vt/<name>.in into a VT model and compare the
//! final screen state with <name>.grid.json.
//!
//! Today the model under test is the QA reference model in support/vtref.rs.
//! When the headless VT lands (M2), implement `ProductVt` below behind the
//! `qa-vt-product` feature and run:
//!   cargo test -p rx-vt --features qa-vt-product --test vt_fixtures
//!
//! Update goldens (review the diff before committing):
//!   UPDATE_GOLDENS=1 cargo test -p rx-vt --test vt_fixtures

mod support {
    pub mod fixtures;
    pub mod vtref;
}

use support::fixtures::{check_golden, load_all, Fixture};
use support::vtref::{GridSnapshot, RefVt};

/// Contract a VT model must satisfy to be driven by the fixture runner.
trait FixtureVt {
    fn feed(&mut self, bytes: &[u8]);
    fn resize(&mut self, cols: u16, rows: u16);
    fn snapshot(&mut self) -> GridSnapshot;
}

impl FixtureVt for RefVt {
    fn feed(&mut self, bytes: &[u8]) {
        RefVt::feed(self, bytes);
    }
    fn resize(&mut self, _cols: u16, _rows: u16) {
        // The reference model does not reflow; resize fixtures are for the product VT.
    }
    fn snapshot(&mut self) -> GridSnapshot {
        self.finish();
        RefVt::snapshot(self)
    }
}

fn run<V: FixtureVt>(fx: &Fixture, mut vt: V, chunks: &[usize]) -> GridSnapshot {
    let mut resizes = fx.meta.resizes.clone();
    resizes.sort_by_key(|r| r.at_offset);
    let mut next_resize = 0;
    let mut i = 0;
    let mut k = 0;
    let input = &fx.input;
    loop {
        while next_resize < resizes.len() && resizes[next_resize].at_offset <= i {
            vt.resize(resizes[next_resize].cols, resizes[next_resize].rows);
            next_resize += 1;
        }
        if i >= input.len() {
            break;
        }
        let mut n = if chunks.is_empty() {
            input.len()
        } else {
            chunks[k % chunks.len()].max(1)
        };
        if next_resize < resizes.len() {
            n = n.min(resizes[next_resize].at_offset.saturating_sub(i).max(1));
        }
        let end = (i + n).min(input.len());
        vt.feed(&input[i..end]);
        i = end;
        k += 1;
    }
    vt.snapshot()
}

#[test]
fn fixtures_exist() {
    let all = load_all();
    assert!(
        all.len() >= 20,
        "expected seeded fixtures, found {}",
        all.len()
    );
}

#[test]
fn reference_model_matches_goldens() {
    let mut failures = Vec::new();
    for fx in load_all() {
        let actual = run(&fx, RefVt::new(fx.meta.cols, fx.meta.rows), &fx.meta.chunks);
        let result = std::panic::catch_unwind(|| check_golden(&fx.name, &fx.golden_path, &actual));
        if let Err(e) = result {
            let msg = e
                .downcast_ref::<String>()
                .cloned()
                .or_else(|| e.downcast_ref::<&str>().map(|s| s.to_string()))
                .unwrap_or_default();
            failures.push(msg);
        }
        if let Some(issue) = &fx.meta.known_issue {
            eprintln!("known issue in {}: {issue}", fx.name);
        }
    }
    assert!(
        failures.is_empty(),
        "{} fixture(s) failed:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

#[test]
fn reference_model_is_chunk_invariant() {
    for fx in load_all() {
        if !fx.meta.check_byte_by_byte {
            continue;
        }
        let whole = run(&fx, RefVt::new(fx.meta.cols, fx.meta.rows), &[]);
        let bytes = run(&fx, RefVt::new(fx.meta.cols, fx.meta.rows), &[1]);
        let threes = run(&fx, RefVt::new(fx.meta.cols, fx.meta.rows), &[3, 1, 2]);
        assert_eq!(whole, bytes, "{}: byte-by-byte feed differs", fx.name);
        assert_eq!(whole, threes, "{}: 3/1/2 chunking differs", fx.name);
    }
}

#[test]
fn every_fixture_has_input_and_case() {
    for fx in load_all() {
        assert!(
            fx.meta.cols > 0 && fx.meta.rows > 0,
            "{}: zero size",
            fx.name
        );
        assert!(
            !fx.meta.description.is_empty(),
            "{}: empty description",
            fx.name
        );
    }
}

// Product VT hook. Enable once rx-vt exposes a headless model that can produce
// a GridSnapshot (directly or through an adapter).
#[cfg(feature = "qa-vt-product")]
mod product {
    use super::*;

    #[test]
    fn product_model_matches_goldens() {
        // Replace with the product adapter implementing FixtureVt.
        let _ = compile_error!(
            "qa-vt-product: wire ProductVt adapter to rx-vt headless model before enabling"
        );
    }
}

#[test]
#[ignore = "product headless VT not implemented on v2 (M2); enable feature qa-vt-product once an adapter exists"]
fn product_vt_matches_goldens_pending() {}
