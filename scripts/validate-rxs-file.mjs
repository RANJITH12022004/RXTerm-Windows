#!/usr/bin/env node
// Validate one or more RXS JSON files against spec/rxs-1.schema.json.
// Usage: node scripts/validate-rxs-file.mjs <file.rxs.json> [...]
import { readFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { createRequire } from "node:module";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const require = createRequire(join(root, "apps", "desktop", "package.json"));

let Ajv2020;
try {
  ({ default: Ajv2020 } = require("ajv/dist/2020.js"));
} catch {
  console.error("ajv is required as a desktop dependency for schema validation");
  process.exit(2);
}
let addFormats;
try {
  ({ default: addFormats } = require("ajv-formats"));
} catch {
  addFormats = null;
}

const files = process.argv.slice(2);
if (files.length === 0) {
  console.error("usage: validate-rxs-file.mjs <file.rxs.json> [...]");
  process.exit(2);
}
const schema = JSON.parse(readFileSync(join(root, "spec", "rxs-1.schema.json"), "utf8"));
const ajv = new Ajv2020({ allErrors: true, strict: false });
if (addFormats) addFormats(ajv);
const validate = ajv.compile(schema);

let failed = false;
for (const f of files) {
  const doc = JSON.parse(readFileSync(resolve(f), "utf8"));
  if (validate(doc)) {
    console.log(`${f}: valid`);
  } else {
    failed = true;
    console.error(`${f}: invalid`, validate.errors);
  }
}
process.exit(failed ? 1 : 0);
