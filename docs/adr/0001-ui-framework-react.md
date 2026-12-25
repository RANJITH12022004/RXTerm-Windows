# ADR 0001: UI framework is React + TypeScript + Vite

- **Status:** Accepted
- **Date:** 2026-12-25
- **Deciders:** Ranjith Kumar Dasari (owner decision; overrides SolidJS proposal)

## Context

V2 needs a UI layer for panels, tabs, replay controls, export wizard and settings. Terminal pixels are drawn by xterm.js; recording, parsing and redaction run in Rust. Bixxie proposed SolidJS for a smaller runtime; Maxxie and Roxxie preferred React.

## Decision

Use **React (19.x) + TypeScript + Vite**, with Zustand for UI state.

## Consequences

- Continuity with V1 and Ranjith's other React projects.
- Broad Testing Library / agent-example ecosystem.
- Slightly larger UI bundle than SolidJS; acceptable inside Tauri.
- If M1 profiling shows panel-render issues, optimise panels without changing framework.
