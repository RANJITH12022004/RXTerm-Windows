//! .rxrec frame type codes (recorder-spec §1.5).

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

/// Header flag: file was closed cleanly.
pub const FLAG_CLOSED_CLEANLY: u32 = 1 << 3;

/// Frame flag: payload is zstd-compressed.
pub const FRAME_FLAG_ZSTD: u8 = 1;
