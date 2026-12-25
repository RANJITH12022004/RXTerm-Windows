//! 64-byte little-endian .rxrec file header.

use crate::crc::crc32c;
use crate::le::{u16_le, u32_le, u64_le};

/// Magic: `RXREC\0` + format tag `0x02 0x00`.
pub const MAGIC: [u8; 8] = [b'R', b'X', b'R', b'E', b'C', 0x00, 0x02, 0x00];
pub const HEADER_LEN: usize = 64;
/// Supported header major version (u16 LE at offset 8).
pub const HEADER_MAJOR: u16 = 1;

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
pub enum HeaderError {
    TooShort,
    BadMagic,
    UnsupportedMajor(u16),
    CrcMismatch,
}

/// Encode a 64-byte header. CRC32C covers bytes `0..60`; stored at `60..64`.
pub fn encode(h: &Header) -> [u8; HEADER_LEN] {
    let mut b = [0u8; HEADER_LEN];
    b[..8].copy_from_slice(&MAGIC);
    b[8..10].copy_from_slice(&HEADER_MAJOR.to_le_bytes());
    b[10..12].copy_from_slice(&0u16.to_le_bytes());
    b[12..16].copy_from_slice(&h.flags.to_le_bytes());
    b[16..32].copy_from_slice(&h.recording_id);
    b[32..48].copy_from_slice(&h.session_id);
    b[48..56].copy_from_slice(&h.start_unix_ms.to_le_bytes());
    b[56..58].copy_from_slice(&h.cols.to_le_bytes());
    b[58..60].copy_from_slice(&h.rows.to_le_bytes());
    let crc = crc32c(&b[..60]);
    b[60..64].copy_from_slice(&crc.to_le_bytes());
    b
}

/// Decode and verify a 64-byte header.
pub fn decode(b: &[u8]) -> Result<Header, HeaderError> {
    if b.len() < HEADER_LEN {
        return Err(HeaderError::TooShort);
    }
    if b[..8] != MAGIC {
        return Err(HeaderError::BadMagic);
    }
    let major = u16_le(b, 8);
    if major != HEADER_MAJOR {
        return Err(HeaderError::UnsupportedMajor(major));
    }
    if crc32c(&b[..60]) != u32_le(b, 60) {
        return Err(HeaderError::CrcMismatch);
    }
    let mut header = Header {
        flags: u32_le(b, 12),
        recording_id: [0; 16],
        session_id: [0; 16],
        start_unix_ms: u64_le(b, 48),
        cols: u16_le(b, 56),
        rows: u16_le(b, 58),
    };
    header.recording_id.copy_from_slice(&b[16..32]);
    header.session_id.copy_from_slice(&b[32..48]);
    Ok(header)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::FLAG_CLOSED_CLEANLY;

    fn sample() -> Header {
        Header {
            flags: FLAG_CLOSED_CLEANLY,
            recording_id: [0x11; 16],
            session_id: [0x22; 16],
            start_unix_ms: 1_798_000_000_000,
            cols: 80,
            rows: 24,
        }
    }

    #[test]
    fn round_trip() {
        let enc = encode(&sample());
        assert_eq!(enc.len(), HEADER_LEN);
        assert_eq!(decode(&enc).unwrap(), sample());
    }

    #[test]
    fn bitflip_detected() {
        let mut enc = encode(&sample());
        enc[56] ^= 0xFF;
        assert_eq!(decode(&enc).unwrap_err(), HeaderError::CrcMismatch);
    }
}
