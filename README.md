# RXTerm

Native terminal emulator. **V2** rewrite on the `v2` branch: **Tauri 2**, Rust workspace, **React + TypeScript + Vite**, **xterm.js**. Licence: MIT.

```bash
# From repo root — starts the Tauri app (apps/desktop)
npm start
# or
npm run dev
```

Frontend package lives in `apps/desktop` (`npm ci` there first). See [README.v2.md](README.v2.md) for layout and owner decisions.

V1 Electron / Python sources are **removed** from this branch (unauthenticated WS on `:8765`, `webSecurity: false`). Feature inventory for parity tracking: [docs/v1-feature-parity.md](docs/v1-feature-parity.md). Historical UI screenshots remain under `Screenshots/`.
