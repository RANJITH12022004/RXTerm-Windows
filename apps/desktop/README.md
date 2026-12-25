# RXTerm desktop (V2)

Tauri 2 + React 19 + TypeScript + Vite shell. Terminal rendering will use xterm.js (dependency present; wired in M1).

## Develop

```bash
npm install
npm run tauri dev
```

## Check

```bash
npm run lint
npm run typecheck
npm run test
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

Animation is CSS only. Do not add GSAP, Anime.js, Barba.js, or Motion.
