//! rx-record — flight recorder and `.rxrec` codec.
//!
//! Binary format follows recorder-spec §1.5 / §1.6:
//! - 64-byte little-endian header, CRC32C over bytes `0..60`
//! - Metadata: `u32` LE length (max 65 536) + UTF-8 JSON
//! - Frames: `u32` LE `frame_len` = **12 + payload length** (type through payload),
//!   **excluding** the trailing CRC32C over type..payload
//!
//! Flight recorder remains **off by default** (ADR 0003); this crate provides
//! the on-disk codec used when recording is explicitly enabled.

pub mod crc;
pub mod file;
pub mod frame;
pub mod header;
mod le;
pub mod types;

pub use crc::crc32c;
pub use file::{
    encode as encode_file, read as read_file, replay_output, ReadError, ReadResult, StopReason,
    MAX_METADATA_LEN,
};
pub use frame::{Frame, FrameStop, FRAME_FIXED_LEN, MAX_FRAME_LEN, MIN_FRAME_LEN};
pub use header::{Header, HeaderError, HEADER_LEN, HEADER_MAJOR, MAGIC};
pub use types::{
    CMD_END, CMD_START, CWD, FLAG_CLOSED_CLEANLY, FRAME_FLAG_ZSTD, INDEX, INPUT, KEYFRAME, MARK,
    OUTPUT, PAD, RESIZE, SESSION_END,
};

/// Placeholder identity for smoke tests / workspace wiring.
pub fn crate_name() -> &'static str {
    "rx-record"
}

#[cfg(test)]
mod tests {
    use super::crate_name;

    #[test]
    fn stub_name_matches() {
        assert_eq!(crate_name(), "rx-record");
    }
}
