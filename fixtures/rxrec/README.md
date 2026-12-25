# .rxrec fixtures

Binary, checksummed recording format from recorder-spec §1.5/§1.6 (Roxxie ruling: JSONL in plan-final is outdated).

| File | Purpose |
|---|---|
| `good.rxrec` | Valid recording: OUTPUT, RESIZE, OUTPUT split inside a UTF-8 sequence, MARK, an unknown frame type 0x55, SESSION_END. |
| `truncated_tail.rxrec` | `good.rxrec` with the last 7 bytes cut off (torn write). Recovery keeps all frames but the last. |
| `bitflip_frame.rxrec` | One payload bit flipped in the second frame. Reader stops with a CRC mismatch after the first frame. |
| `bitflip_header.rxrec` | Header `cols` byte flipped. Reader rejects the file (header CRC32C). |

Generated and checked by `crates/rx-record/tests/rxrec_integrity.rs` against the QA reference codec in `crates/rx-record/tests/support/rxrec.rs`:

```bash
cargo test -p rx-record --test rxrec_integrity
UPDATE_GOLDENS=1 cargo test -p rx-record --test rxrec_integrity   # rewrite fixtures
```

Layout assumptions where the spec is silent: metadata block is prefixed by a u32 LE length; `frame_len` counts every byte after the length field, including the 4-byte CRC, so `frame_len = 12 + payload_len + 4`; frame CRC32C covers type..payload.
