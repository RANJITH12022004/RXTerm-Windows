//! Property tests: VT screen state must not depend on how the byte stream is
//! split across reads (PTY reads split escape sequences and UTF-8 anywhere).
//!
//! Runs against the QA reference model today. The same properties should be
//! pointed at the product headless VT once it exists (M2).

mod support {
    pub mod vtref;
}

use proptest::prelude::*;
use support::vtref::run_chunked;

/// Fragments that exercise the parser states.
fn fragment() -> impl Strategy<Value = Vec<u8>> {
    prop_oneof![
        "[a-zA-Z0-9 ]{0,8}".prop_map(|s| s.into_bytes()),
        Just(b"\r\n".to_vec()),
        Just(b"\r".to_vec()),
        Just(b"\t".to_vec()),
        Just(b"\x08".to_vec()),
        (0u16..12, 0u16..30).prop_map(|(r, c)| format!("\x1b[{r};{c}H").into_bytes()),
        (0u8..4).prop_map(|n| format!("\x1b[{n}J").into_bytes()),
        (0u8..3).prop_map(|n| format!("\x1b[{n}K").into_bytes()),
        (0u8..5).prop_map(|n| format!("\x1b[{}A", n + 1).into_bytes()),
        prop::sample::select(vec![
            b"\x1b[31m".to_vec(),
            b"\x1b[1;4m".to_vec(),
            b"\x1b[0m".to_vec(),
            b"\x1b[38;5;208m".to_vec(),
            b"\x1b[48;2;1;2;3m".to_vec(),
            b"\x1b[7m".to_vec(),
            b"\x1b[?25l".to_vec(),
            b"\x1b[?25h".to_vec(),
            b"\x1b[?1049h".to_vec(),
            b"\x1b[?1049l".to_vec(),
            b"\x1b[?2004h".to_vec(),
            b"\x1b7".to_vec(),
            b"\x1b8".to_vec(),
            b"\x1b[6n".to_vec(),
            b"\x1b]133;A\x07".to_vec(),
            b"\x1b]133;B\x1b\\".to_vec(),
            b"\x1b]133;C\x07".to_vec(),
            b"\x1b]133;D;0\x1b\\".to_vec(),
            b"\x1b]7;file://h/tmp\x07".to_vec(),
            b"\x1b]0;title\x07".to_vec(),
            b"\x1b]133;A\x1b".to_vec(),
            "é€漢字😀".as_bytes().to_vec(),
            "e\u{301}".as_bytes().to_vec(),
        ]),
    ]
}

fn stream() -> impl Strategy<Value = Vec<u8>> {
    prop::collection::vec(fragment(), 0..40).prop_map(|parts| parts.concat())
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 256, ..ProptestConfig::default() })]

    /// Any chunking gives the same snapshot as a single feed.
    #[test]
    fn chunk_split_invariance(data in stream(), chunks in prop::collection::vec(1usize..9, 1..6)) {
        let whole = run_chunked(20, 6, &data, &[]);
        let split = run_chunked(20, 6, &data, &chunks);
        prop_assert_eq!(whole, split);
    }

    /// Byte-by-byte feeding is the worst case for split sequences.
    #[test]
    fn byte_by_byte_invariance(data in stream()) {
        let whole = run_chunked(12, 4, &data, &[]);
        let bytes = run_chunked(12, 4, &data, &[1]);
        prop_assert_eq!(whole, bytes);
    }

    /// Arbitrary bytes (including invalid UTF-8 and stray controls) never panic
    /// and stay chunk-invariant.
    #[test]
    fn arbitrary_bytes_no_panic(data in prop::collection::vec(any::<u8>(), 0..200), n in 1usize..5) {
        let whole = run_chunked(10, 4, &data, &[]);
        let split = run_chunked(10, 4, &data, &[n]);
        prop_assert_eq!(whole, split);
    }
}
