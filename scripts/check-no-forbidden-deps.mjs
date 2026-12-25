#!/usr/bin/env node
/**
 * Fail if GSAP, Anime.js, Barba.js, or Motion appear in the V2 dependency tree.
 */
import { createRequire } from "node:module";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const __dirname = dirname(fileURLToPath(import.meta.url));
const desktopRoot = join(__dirname, "..", "apps", "desktop");
const forbidden = [
  "gsap",
  "animejs",
  "anime",
  "@barba/core",
  "barba.js",
  "motion",
  "framer-motion",
  "@motionone/dom",
];

const pkg = JSON.parse(readFileSync(join(desktopRoot, "package.json"), "utf8"));
const declared = {
  ...pkg.dependencies,
  ...pkg.devDependencies,
  ...pkg.optionalDependencies,
  ...pkg.peerDependencies,
};

const hits = Object.keys(declared).filter((name) =>
  forbidden.some((f) => name === f || name.startsWith(`${f}/`)),
);

if (hits.length) {
  console.error("Forbidden animation dependencies declared:", hits.join(", "));
  process.exit(1);
}

const require = createRequire(join(desktopRoot, "package.json"));
for (const name of forbidden) {
  try {
    require.resolve(name);
    console.error(`Forbidden package resolvable from apps/desktop: ${name}`);
    process.exit(1);
  } catch {
    // not installed — good
  }
}

const lockPath = join(desktopRoot, "package-lock.json");
try {
  const lock = readFileSync(lockPath, "utf8");
  for (const name of forbidden) {
    const patterns = [
      `"node_modules/${name}"`,
      `"${name}":`,
      `"node_modules/${name}/`,
    ];
    if (patterns.some((p) => lock.includes(p))) {
      // Avoid false positives on unrelated substrings by checking package keys
      const lockJson = JSON.parse(lock);
      const packages = lockJson.packages || {};
      const bad = Object.keys(packages).filter(
        (key) =>
          key === `node_modules/${name}` ||
          key.endsWith(`/node_modules/${name}`),
      );
      if (bad.length) {
        console.error(`Forbidden package in lockfile: ${name} (${bad.join(", ")})`);
        process.exit(1);
      }
    }
  }
} catch (err) {
  if (err && err.code !== "ENOENT") throw err;
  console.warn("package-lock.json missing; skipped lockfile scan");
}

console.log("No forbidden animation libraries in apps/desktop dependency tree.");
