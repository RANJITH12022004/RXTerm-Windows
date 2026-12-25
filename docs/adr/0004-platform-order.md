# ADR 0004: Platform order Windows → Linux → macOS

- **Status:** Accepted
- **Date:** 2026-12-25
- **Deciders:** Ranjith Kumar Dasari

## Context

RXTerm V1 was Windows-only. V2 targets all three desktop platforms. Product focus and CI strategy can diverge.

## Decision

1. **Product focus:** Windows first, then Linux, then macOS (Linux/macOS polish completes in M9).
2. **CI from M0:** GitHub Actions builds and tests on `windows-latest`, `ubuntu-latest`, and `macos-latest` so portability does not rot.

## Consequences

- Feature work prioritises Windows shells (pwsh, Windows PowerShell, cmd, WSL, Git Bash) in M1–M8.
- CI failures on Linux/macOS still block merges even when those platforms are unfinished for end users.
