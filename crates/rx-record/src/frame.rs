//! .rxrec frame encode/decode (recorder-spec §1.5).
//!
//! Layout (all multi-byte integers little-endian):
//! ```text
//! u32 frame_len   // = 12 + payload_len; covers type..payload; EXCLUDES CRC
//! u8  type
//! u8  flags
//! u16 reserved    // 0
//! u64 t_us
//! u8  payload[payload_len]
//! u32 crc32c      // over type..payload (not counted in frame_len)
//! ```

use crate::crc::crc32c;
use crate::le::{u32_le, u64_le};

/// Fixed header bytes inside a frame body (type, flags, reserved, t_us).
pub const FRAME_FIXED_LEN: usize = 12;
/// Smallest valid `frame_len` (empty payload).
pub const MIN_FRAME_LEN: u32 = FRAME_FIXED_LEN as u32;
/// Guard against absurd `frame_len` values (payload size limit).
pub const MAX_FRAME_LEN: u32 = 64 * 1024 * 1024;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Frame {
    pub kind: u8,
    pub flags: u8,
    pub t_us: u64,
    pub payload: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FrameStop {
    /// Caller should treat remaining bytes as a torn write.
    TruncatedTail,
    BadFrameLength,
    CrcMismatch,
}

/// Encode one frame. `frame_len` excludes the trailing CRC32C.
pub fn encode(f: &Frame) -> Vec<u8> {
    let payload_len = f.payload.len();
    let frame_len = (FRAME_FIXED_LEN + payload_len) as u32;
    let mut body = Vec::with_capacity(FRAME_FIXED_LEN + payload_len);
    body.push(f.kind);
    body.push(f.flags);
    body.extend_from_slice(&0u16.to_le_bytes());
    body.extend_from_slice(&f.t_us.to_le_bytes());
    body.extend_from_slice(&f.payload);
    debug_assert_eq!(body.len(), frame_len as usize);
    let crc = crc32c(&body);
    let mut out = Vec::with_capacity(4 + body.len() + 4);
    out.extend_from_slice(&frame_len.to_le_bytes());
    out.extend_from_slice(&body);
    out.extend_from_slice(&crc.to_le_bytes());
    out
}

/// Try to decode one frame at `off`. On success returns `(frame, next_offset)`.
/// On a recoverable stop, returns `Err(FrameStop)` without consuming past `off`
/// for length/CRC failures after a partial read — caller uses `off` as
/// `last_good_offset` when the previous frames were valid.
pub fn decode_at(b: &[u8], off: usize) -> Result<(Frame, usize), FrameStop> {
    if b.len() - off < 4 {
        return Err(FrameStop::TruncatedTail);
    }
    let frame_len = u32_le(b, off);
    if !(MIN_FRAME_LEN..=MAX_FRAME_LEN).contains(&frame_len) {
        return Err(FrameStop::BadFrameLength);
    }
    // length field + body + trailing CRC
    let total = 4 + frame_len as usize + 4;
    if b.len() - off < total {
        return Err(FrameStop::TruncatedTail);
    }
    let body_start = off + 4;
    let body_end = body_start + frame_len as usize;
    let body = &b[body_start..body_end];
    let stored = u32_le(b, body_end);
    if crc32c(body) != stored {
        return Err(FrameStop::CrcMismatch);
    }
    let frame = Frame {
        kind: body[0],
        flags: body[1],
        t_us: u64_le(body, 4),
        payload: body[FRAME_FIXED_LEN..].to_vec(),
    };
    Ok((frame, off + total))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types;

    #[test]
    fn frame_len_excludes_crc() {
        let f = Frame {
            kind: types::OUTPUT,
            flags: 0,
            t_us: 42,
            payload: b"hi".to_vec(),
        };
        let enc = encode(&f);
        let stored_len = u32_le(&enc, 0);
        assert_eq!(
            stored_len,
            (FRAME_FIXED_LEN + 2) as u32,
            "frame_len must be 12 + payload_len, not including CRC"
        );
        // wire size = 4 (len) + frame_len + 4 (crc)
        assert_eq!(enc.len(), 4 + stored_len as usize + 4);
        let (decoded, next) = decode_at(&enc, 0).unwrap();
        assert_eq!(decoded, f);
        assert_eq!(next, enc.len());
    }

    #[test]
    fn empty_payload_min_frame_len() {
        let f = Frame {
            kind: types::SESSION_END,
            flags: 0,
            t_us: 0,
            payload: vec![],
        };
        let enc = encode(&f);
        assert_eq!(u32_le(&enc, 0), MIN_FRAME_LEN);
        let (decoded, _) = decode_at(&enc, 0).unwrap();
        assert_eq!(decoded, f);
    }

    #[test]
    fn crc_mismatch_stops() {
        let f = Frame {
            kind: types::OUTPUT,
            flags: 0,
            t_us: 1,
            payload: b"abc".to_vec(),
        };
        let mut enc = encode(&f);
        // flip a payload byte (inside body, after fixed header)
        enc[4 + FRAME_FIXED_LEN] ^= 0x01;
        assert_eq!(decode_at(&enc, 0).unwrap_err(), FrameStop::CrcMismatch);
    }

    #[test]
    fn absurd_length_rejected() {
        let mut enc = encode(&Frame {
            kind: types::OUTPUT,
            flags: 0,
            t_us: 0,
            payload: b"x".to_vec(),
        });
        enc[0..4].copy_from_slice(&u32::MAX.to_le_bytes());
        assert_eq!(decode_at(&enc, 0).unwrap_err(), FrameStop::BadFrameLength);
    }
}
