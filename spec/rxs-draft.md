# RXS export format (draft)

**Status:** Draft for M0  
**Schema id:** `rxs`  
**Version:** `1.0`  
**Machine schema:** [`rxs-1.schema.json`](./rxs-1.schema.json)

RXS (RXTerm Session export) is the AI-readable export produced by bug capture and the export wizard (M4). This draft locks the shape so later milestones can implement writers against a stable contract.

## Files

| File | Role |
|---|---|
| `<name>.rxs.md` | Primary AI-facing document |
| `<name>.rxs.json` | Canonical structured form (`schema: "rxs"`, `version: "1.x"`) |
| `<name>.cast` | Optional asciicast v3 for standard players |
| `<name>.partNN.rxs.md` | Chunks split on command boundaries when over the size budget (~24k tokens default) |
| `.rxbundle` | Zip of the above when sharing several files, plus a manifest of SHA-256 hashes |

On-disk recording storage is binary checksummed **`.rxrec`** (not JSONL). JSONL is **not** the recording or public export contract; RXS JSON is the interchange format.

## JSON document (canonical)

Top-level object:

- `schema` — always `"rxs"`
- `version` — semver string, major `1` for this draft
- `kind` — e.g. `bug_capture` | `session_export` | `manual_range`
- `generator` — `{ app, version }`
- `created_at` — ISO-8601 timestamp
- `session` — host OS, shell, terminal size, starting cwd, session id
- `redaction` — whether applied, policy name, counts by type, placeholder format
- `summary` — command counts, failures, short text
- `commands[]` — ordered command blocks
- `note` — optional user note (expected vs actual)
- `environment` — optional facts (tool versions, git branch); env **names** only, never values
- `integrity` — optional `{ sha256 }` over a canonical serialisation (defined in M4)

### Command object

- `seq` — 1-based sequence in the export
- `command` — command text (never raw keystrokes)
- `cwd`, `git` — optional context
- `exit_code`, `duration_ms`
- `output` — ANSI-stripped text; long output keeps head 40 + tail 80 lines with `output_truncated`
- `source` — `typed` | `paste` | `nl` | `rerun` | `unknown`
- `boundary_confidence` — `high` | `medium` | `low` (shell integration vs fallback)

Placeholder format for redactions: `[REDACTED:<type>:<n>]` (stable per secret within an export).

## Markdown document (primary for AI)

Suggested structure:

1. Short preamble explaining RXS
2. Summary
3. Timeline table
4. Per-command blocks
5. User note
6. Environment facts

Example command block:

```markdown
### [7] npm test  (exit 1, 4.8s, cwd ~/projects/api, branch main*)
    $ npm test
    Error: Cannot find module './config'
```

## Compatibility rules

- Unknown fields are ignored by readers.
- Breaking changes bump the major version and get a new schema file.
- ANSI escapes are stripped from text output (kept in `.cast`).
- Progress-bar / redraw noise is collapsed via the headless VT before export (M2/M4).

## Open items for M4

- Exact canonical JSON serialisation for `integrity.sha256`
- Chunk size defaults and part naming
- Manifest format inside `.rxbundle`
- Import of asciicast and best-effort V1 `.nexrec`
