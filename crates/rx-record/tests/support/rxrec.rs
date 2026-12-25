//! Reference .rxrec codec and recovery reader for QA (recorder-spec §1.5, §1.6).
//!
//! QA scaffolding, not product code. Used to build fixtures and to specify the
//! expected integrity and recovery behaviour until rx-record implements .rxrec.
//!
//! Layout assumptions (spec leaves the metadata length prefix width open):
//! - 64-byte little-endian header, CRC32C over bytes 0..60 stored at 60..64.
//! - Metadata: u32 LE length, then UTF-8 JSON.
//! - Frame: u32 LE frame_len (bytes after this field, including the CRC),
//!   u8 type, u8 flags, u16 reserved, u64 t_us, payload, u32 CRC32C over
//!   type..payload. So frame_len = 12 + payload_len + 4.

#![allow(dead_code)]

pub const MAGIC: [u8; 8] = [b'R', b'X', b'R', b'E', b'C', 0x00, 0x02, 0x00];
pub const HEADER_LEN: usize = 64;
pub const FLAG_CLOSED_CLEANLY: u32 = 1 << 3;
pub const FRAME_FLAG_ZSTD: u8 = 1;
/// Largest frame accepted by the reader (guards absurd frame_len).
pub const MAX_FRAME_LEN: u32 = 64 * 1024 * 1024;

pub mod ty {
    pub const OUTPUT: u8 = 0x01;
    pub const INPUT: u8 = 0x02;
    pub const RESIZE: u8 = 0x03;
    pub const MARK: u8 = 0x04;
    pub const CMD_START: u8 = 0x05;
    pub const CMD_END: u8 = 0x06;
    pub const CWD: u8 = 0x07;
    pub const KEYFRAME: u8 = 0x08;
    pub const SESSION_END: u8 = 0x0B;
    pub const INDEX: u8 = 0x0C;
    pub const PAD: u8 = 0x7F;
}

/// CRC-32C (Castagnoli), reflected, polynomial 0x82F63B78.
pub fn crc32c(data: &[u8]) -> u32 {
    let mut crc: u32 = 0xFFFF_FFFF;
    for &b in data {
        crc ^= b as u32;
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0x82F6_3B78 & mask);
        }
    }
    !crc
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Header {
    pub flags: u32,
    pub recording_id: [u8; 16],
    pub session_id: [u8; 16],
    pub start_unix_ms: u64,
    pub cols: u16,
    pub rows: u16,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Frame {
    pub kind: u8,
    pub flags: u8,
    pub t_us: u64,
    pub payload: Vec<u8>,
}

pub fn encode_header(h: &Header) -> Vec<u8> {
    let mut b = Vec::with_capacity(HEADER_LEN);
    b.extend_from_slice(&MAGIC);
    b.extend_from_slice(&1u16.to_le_bytes());
    b.extend_from_slice(&0u16.to_le_bytes());
    b.extend_from_slice(&h.flags.to_le_bytes());
    b.extend_from_slice(&h.recording_id);
    b.extend_from_slice(&h.session_id);
    b.extend_from_slice(&h.start_unix_ms.to_le_bytes());
    b.extend_from_slice(&h.cols.to_le_bytes());
    b.extend_from_slice(&h.rows.to_le_bytes());
    let crc = crc32c(&b);
    b.extend_from_slice(&crc.to_le_bytes());
    b
}

pub fn encode_frame(f: &Frame) -> Vec<u8> {
    let frame_len = 12 + f.payload.len() as u32 + 4;
    let mut body = Vec::new();
    body.push(f.kind);
    body.push(f.flags);
    body.extend_from_slice(&0u16.to_le_bytes());
    body.extend_from_slice(&f.t_us.to_le_bytes());
    body.extend_from_slice(&f.payload);
    let crc = crc32c(&body);
    let mut out = Vec::with_capacity(4 + body.len() + 4);
    out.extend_from_slice(&frame_len.to_le_bytes());
    out.extend_from_slice(&body);
    out.extend_from_slice(&crc.to_le_bytes());
    out
}

pub fn encode_file(h: &Header, metadata_json: &str, frames: &[Frame]) -> Vec<u8> {
    let mut out = encode_header(h);
    out.extend_from_slice(&(metadata_json.len() as u32).to_le_bytes());
    out.extend_from_slice(metadata_json.as_bytes());
    for f in frames {
        out.extend_from_slice(&encode_frame(f));
    }
    out
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StopReason {
    CleanEof,
    TruncatedTail,
    BadFrameLength,
    FrameCrcMismatch,
}

#[derive(Clone, Debug)]
pub struct ReadResult {
    pub header: Header,
    pub metadata: String,
    pub frames: Vec<Frame>,
    pub stop: StopReason,
    /// Offset just after the last good frame (truncate here to recover).
    pub last_good_offset: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReadError {
    TooShort,
    BadMagic,
    UnsupportedMajor(u16),
    HeaderCrcMismatch,
    BadMetadata,
}

fn u16le(b: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([b[at], b[at + 1]])
}
fn u32le(b: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]])
}
fn u64le(b: &[u8], at: usize) -> u64 {
    let mut a = [0u8; 8];
    a.copy_from_slice(&b[at..at + 8]);
    u64::from_le_bytes(a)
}

/// Read a .rxrec file, stopping at the first bad or torn frame (recovery).
pub fn read_file(b: &[u8]) -> Result<ReadResult, ReadError> {
    if b.len() < HEADER_LEN {
        return Err(ReadError::TooShort);
    }
    if b[..8] != MAGIC {
        return Err(ReadError::BadMagic);
    }
    let major = u16le(b, 8);
    if major != 1 {
        return Err(ReadError::UnsupportedMajor(major));
    }
    if crc32c(&b[..60]) != u32le(b, 60) {
        return Err(ReadError::HeaderCrcMismatch);
    }
    let mut header = Header {
        flags: u32le(b, 12),
        recording_id: [0; 16],
        session_id: [0; 16],
        start_unix_ms: u64le(b, 48),
        cols: u16le(b, 56),
        rows: u16le(b, 58),
    };
    header.recording_id.copy_from_slice(&b[16..32]);
    header.session_id.copy_from_slice(&b[32..48]);

    if b.len() < HEADER_LEN + 4 {
        return Err(ReadError::BadMetadata);
    }
    let mlen = u32le(b, HEADER_LEN) as usize;
    let mstart = HEADER_LEN + 4;
    if b.len() < mstart + mlen {
        return Err(ReadError::BadMetadata);
    }
    let metadata =
        String::from_utf8(b[mstart..mstart + mlen].to_vec()).map_err(|_| ReadError::BadMetadata)?;

    let mut off = mstart + mlen;
    let mut frames = Vec::new();
    let stop;
    loop {
        if off == b.len() {
            stop = StopReason::CleanEof;
            break;
        }
        if b.len() - off < 4 {
            stop = StopReason::TruncatedTail;
            break;
        }
        let frame_len = u32le(b, off);
        if !(16..=MAX_FRAME_LEN).contains(&frame_len) {
            stop = StopReason::BadFrameLength;
            break;
        }
        let total = 4 + frame_len as usize;
        if b.len() - off < total {
            stop = StopReason::TruncatedTail;
            break;
        }
        let body = &b[off + 4..off + total - 4];
        let stored = u32le(b, off + total - 4);
        if crc32c(body) != stored {
            stop = StopReason::FrameCrcMismatch;
            break;
        }
        frames.push(Frame {
            kind: body[0],
            flags: body[1],
            t_us: u64le(body, 4),
            payload: body[12..].to_vec(),
        });
        off += total;
    }
    Ok(ReadResult {
        header,
        metadata,
        frames,
        stop,
        last_good_offset: off,
    })
}

/// Byte-for-byte replay stream: OUTPUT payloads concatenated in order.
pub fn replay_output(frames: &[Frame]) -> Vec<u8> {
    let mut out = Vec::new();
    for f in frames {
        if f.kind == ty::OUTPUT {
            out.extend_from_slice(&f.payload);
        }
    }
    out
}

pub fn sample_header() -> Header {
    Header {
        flags: FLAG_CLOSED_CLEANLY,
        recording_id: [0x11; 16],
        session_id: [0x22; 16],
        start_unix_ms: 1_798_000_000_000,
        cols: 80,
        rows: 24,
    }
}

/// A small recording: output, resize, output with invalid UTF-8, marker, end.
pub fn sample_frames() -> Vec<Frame> {
    vec![
        Frame {
            kind: ty::OUTPUT,
            flags: 0,
            t_us: 0,
            payload: b"$ echo hi\r\n".to_vec(),
        },
        Frame {
            kind: ty::OUTPUT,
            flags: 0,
            t_us: 1_000,
            payload: b"hi\r\n".to_vec(),
        },
        Frame {
            kind: ty::RESIZE,
            flags: 0,
            t_us: 2_000,
            payload: [100u16.to_le_bytes(), 40u16.to_le_bytes()].concat(),
        },
        Frame {
            kind: ty::OUTPUT,
            flags: 0,
            t_us: 3_000,
            payload: vec![0xE2, 0x82],
        },
        Frame {
            kind: ty::OUTPUT,
            flags: 0,
            t_us: 3_100,
            payload: vec![0xAC, b'!'],
        },
        Frame {
            kind: ty::MARK,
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
            kind: ty::SESSION_END,
            flags: 0,
            t_us: 5_000,
            payload: 0i32.to_le_bytes().to_vec(),
        },
    ]
}

pub fn sample_output_stream() -> Vec<u8> {
    let mut v = Vec::new();
    v.extend_from_slice(b"$ echo hi\r\nhi\r\n");
    v.extend_from_slice(&[0xE2, 0x82, 0xAC, b'!']);
    v
}
