//! .rxrec integrity, corruption recovery and byte-for-byte replay tests.
//!
//! Format: binary, checksummed .rxrec (recorder-spec §1.5/§1.6; Roxxie ruling:
//! JSONL in plan-final is outdated).
//!
//! Today these run against the QA reference codec in support/rxrec.rs, which
//! also generates fixtures/rxrec/*.rxrec. When rx-record implements .rxrec,
//! add a product adapter and run with `--features qa-rxrec-api`.
//!
//! **M1 ruling:** recording / `.rxrec` is M3. Every test in this file stays
//! `#[ignore = "M3"]` until the M3 milestone enables them.

mod support {
    pub mod rxrec;
}

use std::fs;
use std::path::{Path, PathBuf};

use support::rxrec::*;

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/rxrec")
}

fn sample() -> Vec<u8> {
    encode_file(
        &sample_header(),
        r#"{"platform":"linux","shell":"bash"}"#,
        &sample_frames(),
    )
}

/// Write fixtures/rxrec when UPDATE_GOLDENS=1, otherwise check they match.
#[ignore = "M3"]
#[test]
fn fixtures_match_reference_encoding() {
    let dir = fixtures();
    let good = sample();
    let mut truncated = good.clone();
    truncated.truncate(good.len() - 7);
    let mut bitflip = good.clone();
    let mid = frame_offsets(&good)[1] + 4 + 12 + 1;
    bitflip[mid] ^= 0x01;
    let mut bad_header = good.clone();
    bad_header[56] ^= 0xFF;
    let files = [
        ("good.rxrec", good),
        ("truncated_tail.rxrec", truncated),
        ("bitflip_frame.rxrec", bitflip),
        ("bitflip_header.rxrec", bad_header),
    ];
    let update = std::env::var("UPDATE_GOLDENS")
        .map(|v| v == "1")
        .unwrap_or(false);
    for (name, bytes) in files {
        let path = dir.join(name);
        if update {
            fs::create_dir_all(&dir).unwrap();
            fs::write(&path, &bytes).unwrap();
        } else {
            let on_disk =
                fs::read(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
            assert_eq!(on_disk, bytes, "{name} differs from reference encoding");
        }
    }
}

fn frame_offsets(b: &[u8]) -> Vec<usize> {
    let mlen = u32::from_le_bytes([b[64], b[65], b[66], b[67]]) as usize;
    let mut off = 68 + mlen;
    let mut v = Vec::new();
    while off + 4 <= b.len() {
        v.push(off);
        let fl = u32::from_le_bytes([b[off], b[off + 1], b[off + 2], b[off + 3]]) as usize;
        off += 4 + fl;
    }
    v
}

#[ignore = "M3"]
#[test]
fn crc32c_known_vector() {
    assert_eq!(crc32c(b"123456789"), 0xE306_9283);
}

#[ignore = "M3"]
#[test]
fn good_file_round_trips_and_checksums_validate() {
    let bytes = fs::read(fixtures().join("good.rxrec")).expect("fixture");
    let r = read_file(&bytes).expect("read");
    assert_eq!(r.stop, StopReason::CleanEof);
    assert_eq!(r.header, sample_header());
    assert_eq!(r.frames, sample_frames());
    assert_eq!(r.last_good_offset, bytes.len());
    assert_eq!(&bytes[..8], &MAGIC);
}

#[ignore = "M3"]
#[test]
fn replay_is_byte_for_byte_including_split_utf8() {
    let bytes = fs::read(fixtures().join("good.rxrec")).expect("fixture");
    let r = read_file(&bytes).unwrap();
    assert_eq!(replay_output(&r.frames), sample_output_stream());
}

#[ignore = "M3"]
#[test]
fn unknown_frame_types_are_skipped_not_fatal() {
    let r = read_file(&sample()).unwrap();
    assert!(r.frames.iter().any(|f| f.kind == 0x55));
    assert_eq!(r.stop, StopReason::CleanEof);
}

#[ignore = "M3"]
#[test]
fn truncated_tail_recovers_to_last_good_frame() {
    let bytes = fs::read(fixtures().join("truncated_tail.rxrec")).expect("fixture");
    let r = read_file(&bytes).expect("header ok");
    assert_eq!(r.stop, StopReason::TruncatedTail);
    let all = sample_frames();
    assert_eq!(r.frames, all[..all.len() - 1]);
    assert!(r.last_good_offset < bytes.len());
    // Recovered prefix is itself a valid file.
    let again = read_file(&bytes[..r.last_good_offset]).unwrap();
    assert_eq!(again.stop, StopReason::CleanEof);
}

#[ignore = "M3"]
#[test]
fn every_truncation_point_recovers_cleanly() {
    let good = sample();
    let offsets = frame_offsets(&good);
    let data_start = offsets[0];
    for cut in data_start..good.len() {
        let r = read_file(&good[..cut]).expect("header intact");
        assert!(offsets.contains(&r.last_good_offset) || r.last_good_offset == data_start);
        let re = read_file(&good[..r.last_good_offset]).unwrap();
        assert_eq!(re.stop, StopReason::CleanEof, "cut {cut}");
    }
}

#[ignore = "M3"]
#[test]
fn bitflip_in_frame_is_detected_and_stops_there() {
    let bytes = fs::read(fixtures().join("bitflip_frame.rxrec")).expect("fixture");
    let r = read_file(&bytes).expect("header ok");
    assert_eq!(r.stop, StopReason::FrameCrcMismatch);
    assert_eq!(
        r.frames.len(),
        1,
        "only the frame before the corrupt one survives"
    );
}

#[ignore = "M3"]
#[test]
fn bitflip_in_header_is_rejected() {
    let bytes = fs::read(fixtures().join("bitflip_header.rxrec")).expect("fixture");
    assert_eq!(read_file(&bytes).unwrap_err(), ReadError::HeaderCrcMismatch);
}

#[ignore = "M3"]
#[test]
fn absurd_frame_length_is_rejected_without_allocation() {
    let mut b = sample();
    let off = frame_offsets(&b)[2];
    b[off..off + 4].copy_from_slice(&u32::MAX.to_le_bytes());
    let r = read_file(&b).unwrap();
    assert_eq!(r.stop, StopReason::BadFrameLength);
    assert_eq!(r.frames.len(), 2);
}

#[ignore = "M3"]
#[test]
fn bad_magic_and_short_files_are_errors() {
    assert_eq!(read_file(&[0u8; 10]).unwrap_err(), ReadError::TooShort);
    let mut b = sample();
    b[0] = b'Y';
    assert_eq!(read_file(&b).unwrap_err(), ReadError::BadMagic);
}

#[ignore = "M3"]
#[test]
fn product_rxrec_reader_pending() {}
