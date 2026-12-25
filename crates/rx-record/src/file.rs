//! Whole-file .rxrec encode / recovery read (recorder-spec §1.5 / §1.6).

use crate::frame::{self, Frame, FrameStop};
use crate::header::{self, Header, HeaderError, HEADER_LEN};
use crate::le::u32_le;

/// Metadata length prefix is `u32` LE; UTF-8 JSON body may be at most this many bytes.
pub const MAX_METADATA_LEN: u32 = 65_536;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReadError {
    Header(HeaderError),
    BadMetadata,
    MetadataTooLarge(u32),
}

impl From<HeaderError> for ReadError {
    fn from(value: HeaderError) -> Self {
        Self::Header(value)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StopReason {
    CleanEof,
    TruncatedTail,
    BadFrameLength,
    FrameCrcMismatch,
}

impl From<FrameStop> for StopReason {
    fn from(value: FrameStop) -> Self {
        match value {
            FrameStop::TruncatedTail => Self::TruncatedTail,
            FrameStop::BadFrameLength => Self::BadFrameLength,
            FrameStop::CrcMismatch => Self::FrameCrcMismatch,
        }
    }
}

#[derive(Clone, Debug)]
pub struct ReadResult {
    pub header: Header,
    pub metadata: String,
    pub frames: Vec<Frame>,
    pub stop: StopReason,
    /// Byte offset just after the last good frame (truncate here to recover).
    pub last_good_offset: usize,
}

/// Encode header + metadata + frames.
///
/// Metadata is written as `u32` LE length (must be ≤ [`MAX_METADATA_LEN`]) followed
/// by UTF-8 JSON bytes.
pub fn encode(h: &Header, metadata_json: &str, frames: &[Frame]) -> Result<Vec<u8>, ReadError> {
    let meta = metadata_json.as_bytes();
    let mlen = meta.len() as u32;
    if mlen > MAX_METADATA_LEN {
        return Err(ReadError::MetadataTooLarge(mlen));
    }
    let mut out = Vec::with_capacity(HEADER_LEN + 4 + meta.len());
    out.extend_from_slice(&header::encode(h));
    out.extend_from_slice(&mlen.to_le_bytes());
    out.extend_from_slice(meta);
    for f in frames {
        out.extend_from_slice(&frame::encode(f));
    }
    Ok(out)
}

/// Read a .rxrec buffer, stopping at the first bad or torn frame (crash recovery).
pub fn read(b: &[u8]) -> Result<ReadResult, ReadError> {
    let hdr = header::decode(b)?;
    if b.len() < HEADER_LEN + 4 {
        return Err(ReadError::BadMetadata);
    }
    let mlen = u32_le(b, HEADER_LEN);
    if mlen > MAX_METADATA_LEN {
        return Err(ReadError::MetadataTooLarge(mlen));
    }
    let mstart = HEADER_LEN + 4;
    let mlen_usize = mlen as usize;
    if b.len() < mstart + mlen_usize {
        return Err(ReadError::BadMetadata);
    }
    let metadata = String::from_utf8(b[mstart..mstart + mlen_usize].to_vec())
        .map_err(|_| ReadError::BadMetadata)?;

    let mut off = mstart + mlen_usize;
    let mut frames = Vec::new();
    let stop;
    loop {
        if off == b.len() {
            stop = StopReason::CleanEof;
            break;
        }
        match frame::decode_at(b, off) {
            Ok((frame, next)) => {
                frames.push(frame);
                off = next;
            }
            Err(reason) => {
                stop = reason.into();
                break;
            }
        }
    }
    Ok(ReadResult {
        header: hdr,
        metadata,
        frames,
        stop,
        last_good_offset: off,
    })
}

/// Concatenate OUTPUT payloads in order (byte-for-byte replay stream).
pub fn replay_output(frames: &[Frame]) -> Vec<u8> {
    let mut out = Vec::new();
    for f in frames {
        if f.kind == crate::types::OUTPUT {
            out.extend_from_slice(&f.payload);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{self, FLAG_CLOSED_CLEANLY};

    fn sample_header() -> Header {
        Header {
            flags: FLAG_CLOSED_CLEANLY,
            recording_id: [0x11; 16],
            session_id: [0x22; 16],
            start_unix_ms: 1_798_000_000_000,
            cols: 80,
            rows: 24,
        }
    }

    fn sample_frames() -> Vec<Frame> {
        vec![
            Frame {
                kind: types::OUTPUT,
                flags: 0,
                t_us: 0,
                payload: b"$ echo hi\r\n".to_vec(),
            },
            Frame {
                kind: types::OUTPUT,
                flags: 0,
                t_us: 1_000,
                payload: b"hi\r\n".to_vec(),
            },
            Frame {
                kind: types::RESIZE,
                flags: 0,
                t_us: 2_000,
                payload: [100u16.to_le_bytes(), 40u16.to_le_bytes()].concat(),
            },
            Frame {
                kind: types::OUTPUT,
                flags: 0,
                t_us: 3_000,
                payload: vec![0xE2, 0x82],
            },
            Frame {
                kind: types::OUTPUT,
                flags: 0,
                t_us: 3_100,
                payload: vec![0xAC, b'!'],
            },
            Frame {
                kind: types::MARK,
                flags: 0,
                t_us: 4_000,
                payload: br#"{"label":"m1"}"#.to_vec(),
            },
            Frame {
                kind: 0x55,
                flags: 0,
                t_us: 4_500,
                payload: b"future frame".to_vec(),
            },
            Frame {
                kind: types::SESSION_END,
                flags: 0,
                t_us: 5_000,
                payload: 0i32.to_le_bytes().to_vec(),
            },
        ]
    }

    #[test]
    fn round_trip_and_replay() {
        let bytes = encode(
            &sample_header(),
            r#"{"platform":"linux","shell":"bash"}"#,
            &sample_frames(),
        )
        .unwrap();
        let r = read(&bytes).unwrap();
        assert_eq!(r.stop, StopReason::CleanEof);
        assert_eq!(r.header, sample_header());
        assert_eq!(r.frames, sample_frames());
        assert_eq!(r.last_good_offset, bytes.len());
        let mut expected = Vec::new();
        expected.extend_from_slice(b"$ echo hi\r\nhi\r\n");
        expected.extend_from_slice(&[0xE2, 0x82, 0xAC, b'!']);
        assert_eq!(replay_output(&r.frames), expected);
    }

    #[test]
    fn truncated_tail_recovers() {
        let good = encode(&sample_header(), "{}", &sample_frames()).unwrap();
        let cut = &good[..good.len() - 7];
        let r = read(cut).unwrap();
        assert_eq!(r.stop, StopReason::TruncatedTail);
        let all = sample_frames();
        assert_eq!(r.frames, all[..all.len() - 1]);
        let again = read(&cut[..r.last_good_offset]).unwrap();
        assert_eq!(again.stop, StopReason::CleanEof);
    }

    #[test]
    fn metadata_cap_enforced() {
        let huge = "x".repeat((MAX_METADATA_LEN as usize) + 1);
        let err = encode(&sample_header(), &huge, &[]).unwrap_err();
        assert!(matches!(err, ReadError::MetadataTooLarge(_)));
    }

    #[test]
    fn unknown_frame_types_kept() {
        let bytes = encode(&sample_header(), "{}", &sample_frames()).unwrap();
        let r = read(&bytes).unwrap();
        assert!(r.frames.iter().any(|f| f.kind == 0x55));
    }

    #[test]
    fn wire_frame_len_is_twelve_plus_payload() {
        let frames = [Frame {
            kind: types::OUTPUT,
            flags: 0,
            t_us: 9,
            payload: b"abcd".to_vec(),
        }];
        let bytes = encode(&sample_header(), "{}", &frames).unwrap();
        let mlen = u32_le(&bytes, HEADER_LEN) as usize;
        let off = HEADER_LEN + 4 + mlen;
        let frame_len = u32_le(&bytes, off);
        assert_eq!(frame_len, 12 + 4);
        // CRC sits immediately after the body; not inside frame_len.
        let body_end = off + 4 + frame_len as usize;
        assert_eq!(bytes.len(), body_end + 4);
    }

    #[test]
    fn rejects_wrong_legacy_frame_len_that_included_crc() {
        // Simulate the incorrect QA bundle layout: frame_len = 12 + payload + 4.
        let payload = b"hi";
        let mut body = Vec::new();
        body.push(types::OUTPUT);
        body.push(0);
        body.extend_from_slice(&0u16.to_le_bytes());
        body.extend_from_slice(&0u64.to_le_bytes());
        body.extend_from_slice(payload);
        let crc = crate::crc::crc32c(&body);
        let wrong_len = (12 + payload.len() + 4) as u32;
        let mut frame = Vec::new();
        frame.extend_from_slice(&wrong_len.to_le_bytes());
        frame.extend_from_slice(&body);
        frame.extend_from_slice(&crc.to_le_bytes());

        let mut file = Vec::new();
        file.extend_from_slice(&header::encode(&sample_header()));
        file.extend_from_slice(&0u32.to_le_bytes()); // empty metadata
        file.extend_from_slice(&frame);

        // Reader expects CRC after `frame_len` body bytes. With the inflated
        // length it either truncates or CRC-mismatches — never silently accepts.
        let r = read(&file).unwrap();
        assert!(
            matches!(
                r.stop,
                StopReason::TruncatedTail | StopReason::FrameCrcMismatch | StopReason::BadFrameLength
            ),
            "wrong frame_len must not parse cleanly, got {:?}",
            r.stop
        );
        assert!(r.frames.is_empty());
    }

}
