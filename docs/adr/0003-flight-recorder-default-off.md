# ADR 0003: Flight recorder off by default

- **Status:** Accepted
- **Date:** 2026-12-25
- **Deciders:** Ranjith Kumar Dasari (overrides plan default ambiguity)

## Context

The flight recorder keeps a recent ring buffer of session output so bug capture can look back after a failure. Always-on recording raises privacy concerns. The merged plan left the default as Ranjith's choice.

## Decision

The flight recorder is **off by default**. Users opt in via settings. When off, no ring buffer is retained. Manual named recordings remain a separate, explicit action (implemented in M3).

## Consequences

- Config defaults and first-run UX must not enable the recorder silently.
- Bug capture that needs "recent past" only works when the recorder was enabled (or a manual recording exists).
- Visible REC indicator still required whenever recording is active (M3).
