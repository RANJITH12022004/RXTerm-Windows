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

Releases use the workflow’s default **`GITHUB_TOKEN`** with `contents: write` (declared in the workflow). No extra PAT is required while everything lives in this repo.

If `GITHUB_TOKEN` is unavailable or lacks permission, the publish job exits with a clear error and does not create a half-published release.

> Historical note: a `RELEASE_REPOS_TOKEN` fine-grained PAT was considered only for publishing into separate Linux/macOS repos. That plan was dropped; do **not** create that secret unless the release strategy changes again.

## Signing

CI builds are **unsigned** until a certificate and notarization secrets are configured. Users may see OS install warnings; that is expected for M0–M8 style automation.

## Recording and latency (product gates)

- **Recordings:** on-disk flight/manual capture uses binary checksummed **`.rxrec`** files (per the recorder spec). JSONL is not the storage format.
- **Latency:** acceptance gate is **p95 keystroke-to-paint under 30 ms**; **16 ms** is a stretch goal.

## Local check

```bash
cd apps/desktop
npm ci
# Example: Linux bundles
npm run tauri build -- --bundles appimage,deb
```
