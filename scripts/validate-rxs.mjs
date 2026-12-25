#!/usr/bin/env node
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { createRequire } from "node:module";

const __dirname = dirname(fileURLToPath(import.meta.url));
const root = join(__dirname, "..");
const require = createRequire(join(root, "apps", "desktop", "package.json"));

let Ajv2020;
try {
  ({ default: Ajv2020 } = require("ajv/dist/2020.js"));
} catch {
  console.error("ajv is required as a desktop dependency for schema validation");
  process.exit(1);
}

let addFormats;
try {
  ({ default: addFormats } = require("ajv-formats"));
} catch {
  addFormats = null;
}

const schema = JSON.parse(
  readFileSync(join(root, "spec", "rxs-1.schema.json"), "utf8"),
);
const sample = JSON.parse(
  readFileSync(join(root, "spec", "examples", "sample.rxs.json"), "utf8"),
);

const ajv = new Ajv2020({ allErrors: true, strict: false });
if (addFormats) addFormats(ajv);

const validate = ajv.compile(schema);
if (!validate(sample)) {
  console.error(validate.errors);
  process.exit(1);
}

console.log("sample.rxs.json validates against rxs-1.schema.json");
