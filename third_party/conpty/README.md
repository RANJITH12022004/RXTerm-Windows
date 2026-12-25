# Bundled Windows ConPTY

RXTerm ships the open-source ConPTY host from NuGet package
**`Microsoft.Windows.Console.ConPTY` `1.25.261218001`** (MIT, © Microsoft Corporation),
alongside `portable-pty` 0.9.

| File | Role |
|---|---|
| `conpty.dll` | Sideloaded ConPTY implementation (`CreatePseudoConsole`, …) |
| `OpenConsole.exe` | Console host launched by the DLL (must match the DLL version) |

`portable-pty` loads `conpty.dll` from the application directory when present and
otherwise falls back to the inbox system ConPTY in `kernel32.dll`. At startup
RXTerm logs which source is in use.

## Fetch (build time)

```bash
node scripts/fetch-conpty.mjs --arch x64
```

The script downloads the pinned `.nupkg`, verifies **SHA-256** of the package and
of each extracted binary against `manifest.json`, and writes:

```
third_party/conpty/out/<arch>/conpty.dll
third_party/conpty/out/<arch>/OpenConsole.exe
```

Those outputs are gitignored. Windows CI runs the fetch before the Tauri build;
`apps/desktop/src-tauri/build.rs` copies the matching arch next to the binary so
sideload works for `--no-bundle` and bundled installs.
