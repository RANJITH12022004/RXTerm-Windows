# ADR 0005: App shell is Tauri 2 with a Rust workspace

- **Status:** Accepted
- **Date:** 2026-12-25
- **Deciders:** Ranjith Kumar Dasari

## Context

V1 used Electron + a Python FastAPI sidecar over an unauthenticated localhost WebSocket. Most of the Python backend was never committed. Alternatives considered: keep Electron + node-pty; native Rust GUI with wgpu; WinUI 3 (Windows-only).

## Decision

- **Tauri 2** hosts the WebView UI.
- A **Rust Cargo workspace** owns PTY (`portable-pty`), headless VT (`alacritty_terminal`), recording, redaction, history, export and optional MCP.
- Terminal renderer remains **xterm.js** (WebGL addon, DOM fallback).
- Licence remains **MIT**.
- V2 development lives on the `v2` branch of **`RANJITH12022004/RXTerm`** (single repo for Windows, Linux, and macOS; formerly `RXTerm-Windows`).

## Consequences

- Single process, Tauri IPC (no loopback API).
- Crate stubs (`rx-pty`, `rx-vt`, `rx-shellint`, `rx-record`, `rx-redact`, `rx-history`, `rx-export`, `rx-mcp`) land in M0; behaviour follows in later milestones.
