#!/usr/bin/env node
/**
 * @xterm/headless cross-check against committed VT goldens (m1-spec §11).
 *
 * Rust `rx-vt` is the source of truth for goldens. This job reports where
 * headless xterm.js disagrees on visible row text; it must not rewrite goldens.
 *
 * Usage (from repo root, after `npm ci` in apps/desktop):
 *   node scripts/vt-xterm-crosscheck.mjs
 */
import { readdir, readFile } from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { createRequire } from "node:module";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const root = path.resolve(__dirname, "..");
const fixturesDir = path.join(root, "fixtures", "vt");
const desktopDir = path.join(root, "apps", "desktop");
const require = createRequire(path.join(desktopDir, "package.json"));
const { Terminal } = require("@xterm/headless");

function trimTrailing(s) {
  return s.replace(/[ \t]+$/g, "");
}

function linesFromTerminal(term, rows) {
  const buffer = term.buffer.active;
  const lines = [];
  for (let row = 0; row < rows; row++) {
    const line = buffer.getLine(row);
    lines.push(trimTrailing(line ? line.translateToString(true) : ""));
  }
  return lines;
}

async function loadCases() {
  const names = (await readdir(fixturesDir))
    .filter((f) => f.endsWith(".case.json"))
    .map((f) => f.replace(/\.case\.json$/, ""))
    .sort();
  const cases = [];
  for (const name of names) {
    const meta = JSON.parse(
      await readFile(path.join(fixturesDir, `${name}.case.json`), "utf8"),
    );
    const input = await readFile(path.join(fixturesDir, `${name}.in`));
    const golden = JSON.parse(
      await readFile(path.join(fixturesDir, `${name}.grid.json`), "utf8"),
    );
    cases.push({ name, meta, input, golden });
  }
  return cases;
}

function writeSync(term, bytes) {
  // Uint8Array keeps UTF-8 multi-byte sequences intact (string latin1 would not).
  const payload = new Uint8Array(bytes);
  return new Promise((resolve) => {
    term.write(payload, () => resolve());
  });
}

async function runCase(c) {
  const cols = c.meta.cols ?? c.golden.cols;
  const rows = c.meta.rows ?? c.golden.rows;
  const term = new Terminal({
    cols,
    rows,
    allowProposedApi: true,
    scrollback: 0,
  });
  await writeSync(term, c.input);
  if (Array.isArray(c.meta.resizes)) {
    for (const r of c.meta.resizes) {
      term.resize(r.cols, r.rows);
    }
  }
  const actual = linesFromTerminal(term, rows);
  const expected = (c.golden.lines || []).map(trimTrailing);
  while (actual.length < expected.length) actual.push("");
  const slice = actual.slice(0, expected.length);
  const match = JSON.stringify(slice) === JSON.stringify(expected);
  term.dispose?.();
  return { match, actual: slice, expected };
}

async function main() {
  try {
    require.resolve("@xterm/headless");
  } catch {
    console.error(
      "Missing @xterm/headless. From apps/desktop run: npm install -D @xterm/headless@5.5.0",
    );
    process.exit(2);
  }

  const cases = await loadCases();
  let failed = 0;
  let known = 0;
  let passed = 0;
  for (const c of cases) {
    const { match, actual, expected } = await runCase(c);
    if (match) {
      passed += 1;
      console.log(`ok   ${c.name}`);
      continue;
    }
    if (c.meta.known_issue) {
      known += 1;
      console.log(`skip ${c.name} (known_issue: ${c.meta.known_issue})`);
      continue;
    }
    failed += 1;
    console.error(`FAIL ${c.name}`);
    console.error("  expected:", JSON.stringify(expected));
    console.error("  actual:  ", JSON.stringify(actual));
  }
  console.log(
    `\n@xterm/headless cross-check: ${passed} ok, ${known} known_issue, ${failed} failed (${cases.length} cases)`,
  );
  // Goldens are authored by Rust rx-vt (SoT). Headless mismatches are expected
  // for the QA reference subset until marked known_issue or product VT lands.
  // Set STRICT=1 to fail the process on mismatches (local / future CI gate).
  if (failed && process.env.STRICT === "1") process.exit(1);
  process.exit(0);
}

main().catch((err) => {
  console.error(err);
  process.exit(2);
});
