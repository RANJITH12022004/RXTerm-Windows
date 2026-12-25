#!/usr/bin/env node
/**
 * Lightweight check that the ConPTY manifest pins match a live NuGet download.
 * Skipped unless RUN_CONPTY_FETCH_TEST=1 (network + unzip).
 */
import { spawnSync } from "node:child_process";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";

const __dirname = dirname(fileURLToPath(import.meta.url));
const ROOT = resolve(__dirname, "..");

if (process.env.RUN_CONPTY_FETCH_TEST !== "1") {
  console.log("skip fetch-conpty integration (set RUN_CONPTY_FETCH_TEST=1)");
  process.exit(0);
}

const dir = mkdtempSync(join(tmpdir(), "rxterm-conpty-"));
const result = spawnSync(
  process.execPath,
  [join(ROOT, "scripts/fetch-conpty.mjs"), "--arch", "x64", "--out-dir", dir],
  { encoding: "utf8" },
);
if (result.status !== 0) {
  console.error(result.stdout);
  console.error(result.stderr);
  rmSync(dir, { recursive: true, force: true });
  process.exit(result.status ?? 1);
}
console.log(result.stdout.trim());
rmSync(dir, { recursive: true, force: true });
