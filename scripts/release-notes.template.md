RXTerm {{TAG}}

Installers (single repo, all platforms):
- Windows: NSIS (.exe) and MSI
- Linux: AppImage and .deb
- macOS: .dmg

Source: this repository (`v2` / tagged commit).
Unsigned CI builds — install warnings on macOS/Windows are expected until code signing is configured.

Recording storage uses binary checksummed `.rxrec` files (not JSONL).
Latency gate: p95 keystroke-to-paint under 30 ms (16 ms stretch goal).
