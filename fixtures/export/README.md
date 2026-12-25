# RXS export goldens

| File | Purpose |
|---|---|
| `bug_capture.rxs.json` | Canonical RXS 1.0 JSON, valid against `spec/rxs-1.schema.json`. Contains one `[REDACTED:api_key:1]` placeholder. |
| `bug_capture.rxs.md` | Matching Markdown export. |
| `bug_capture.cast` | Matching asciicast v3 (relative intervals, `o`, `r`, `m`, `x` events). |

Checked by `crates/rx-export/tests/rxs_roundtrip.rs`: schema validation through `scripts/validate-rxs-file.mjs` (ajv), JSON round trip, Markdown/JSON command consistency, no ESC or secret-like strings, asciicast v3 shape.

```bash
cd apps/desktop && npm ci && cd ../../..
node scripts/validate-rxs-file.mjs fixtures/export/bug_capture.rxs.json
cargo test -p rx-export --test rxs_roundtrip
```

Manual player check once `asciinema` (CLI v3+) is installed: `asciinema play fixtures/export/bug_capture.cast`.
