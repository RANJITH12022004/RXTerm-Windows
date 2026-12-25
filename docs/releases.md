# Releases

RXTerm ships installers for **Windows, Linux, and macOS from this single repository**. Separate OS release repos are not used.

## Trigger

Push a version tag matching `v*`:

```bash
git tag v0.1.0
git push origin v0.1.0
```

The [Release](../.github/workflows/release.yml) workflow builds on `windows-latest`, `ubuntu-latest`, and `macos-latest`, then attaches every artifact to **one** GitHub Release on that tag.

## Artifacts

| Platform | Bundles |
|---|---|
| Windows | NSIS installer (`.exe`), MSI (`.msi`) |
| Linux | AppImage (`.AppImage`), Debian package (`.deb`) |
| macOS | Disk image (`.dmg`) |

## Authentication

The Release workflow defaults to **`contents: read`**. Only the **publish** job elevates to **`contents: write`** so it can create/update the GitHub Release with `GITHUB_TOKEN`. Build jobs stay read-only. No extra PAT is required while everything lives in this repo.

If `GITHUB_TOKEN` is unavailable or lacks permission, the publish job exits with a clear error and does not create a half-published release.

> Historical note: a `RELEASE_REPOS_TOKEN` fine-grained PAT was considered only for publishing into separate Linux/macOS repos. That plan was dropped; do **not** create that secret unless the release strategy changes again.

## Signing

**Installers are unsigned for now.** Code signing and notarization wait on platform certificates and CI secrets (Windows Authenticode, macOS Developer ID + notarization, optional Linux packaging signatures). Until those are configured, users may see OS trust warnings on download/install; that is expected.

## Recording and latency (product gates)

- **Recordings:** on-disk flight/manual capture uses binary checksummed **`.rxrec`** files (per the recorder spec). JSONL is not the storage format.
- **Latency:** acceptance gate is **p95 keystroke-to-paint under 30 ms**; **16 ms** is a stretch goal.

## CI smoke (desktop)

Launch smoke waits for `RXTERM_CI_READY_FILE`, written only after the main window is shown **and** the frontend reports first paint (`ci-frontend-ready` after mount + double `requestAnimationFrame`). It then confirms the process stays alive for a short post-ready hold. A crash between Tauri `setup` and first paint must not pass.

## Deferred: ConPTY installer smoke (Windows)

When bundled ConPTY lands (NuGet `Microsoft.Windows.Console.ConPTY`, M1 / T03 sideload), add a release-workflow step that installs the **NSIS** and **MSI** artifacts and asserts `conpty.dll` + `OpenConsole.exe` resolve next to the app binary (same pin + SHA checks as the fetch script). Not implemented in this workflow yet.

## Local check

```bash
cd apps/desktop
npm ci
# Example: Linux bundles
npm run tauri build -- --bundles appimage,deb
```
