#!/usr/bin/env node
/**
 * CI: assert window.__RXTERM_TEST__ (and the install module) are absent from
 * the production Vite build under apps/desktop/dist.
 */
import { readdirSync, readFileSync, statSync, existsSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const repoRoot = join(dirname(fileURLToPath(import.meta.url)), "..");
const dist = join(repoRoot, "apps", "desktop", "dist");
const needles = ["__RXTERM_TEST__", "installTestHooks"];

function walk(dir, out = []) {
  for (const name of readdirSync(dir)) {
    const p = join(dir, name);
    if (statSync(p).isDirectory()) walk(p, out);
    else if (/\.(js|mjs|cjs|html|css|map)$/i.test(name)) out.push(p);
  }
  return out;
}

if (!existsSync(dist)) {
  console.error(
    `error: production dist missing at ${dist}; run: npm --prefix apps/desktop run build`,
  );
  process.exit(2);
}

const files = walk(dist);
const hits = [];
for (const file of files) {
  const text = readFileSync(file, "utf8");
  for (const needle of needles) {
    if (text.includes(needle)) {
      hits.push(`${file}: contains ${needle}`);
    }
  }
}

if (hits.length) {
  console.error("FAIL: test hooks leaked into production build:");
  for (const h of hits) console.error("  " + h);
  process.exit(1);
}

console.log(
  `OK: no test-hook symbols in ${files.length} production assets under apps/desktop/dist`,
);
process.exit(0);
