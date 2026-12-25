# RXTerm

A Windows terminal workspace built around an Electron desktop shell, xterm.js, and natural-language command assistance.

The project addresses context switching between a shell, file explorer, system monitor and command documentation. The public source includes the desktop client and AI integration.

## Features in the client

- Multiple terminal tabs, connected to a local session service over WebSockets.
- Natural-language command preview, command autocomplete and contextual explanations.
- Error suggestions with a comparison of the original and suggested commands.
- File explorer, command history, saved snippets, system metrics and session replay views.

The AI bridge uses Gemini, a local SQLite response cache and a demo-mode fallback for natural-language requests. Generated commands still require review.

## Architecture

| Layer | Code |
|---|---|
| Desktop shell and process lifecycle | [electron/](electron/) |
| Terminal workspace and tools | [renderer/](renderer/) |
| Gemini integration and response cache | [backend/ai_bridge.py](backend/ai_bridge.py) |
| Windows source and packaging configuration | [package.json](package.json) |

## Demo and development status

[View screenshots from the Windows prototype](Screenshots/).

This repository is a partial public source snapshot. The desktop and renderer code reference a local backend for terminal sessions, history, metrics and recordings, but the backend entry point and PTY implementation are not included in the current tree. A complete application build therefore requires additional backend files.

To inspect the renderer on an equipped development machine:

```bash
npm ci
npm run dev:renderer
```

Terminal-backed operations require the missing local service.

## License

[MIT](LICENSE)
