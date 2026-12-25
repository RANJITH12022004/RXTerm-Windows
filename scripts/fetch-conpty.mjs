#!/usr/bin/env node
/**
 * Download Microsoft.Windows.Console.ConPTY, verify SHA-256, extract
 * conpty.dll + OpenConsole.exe for the requested arch.
 *
 * Usage: node scripts/fetch-conpty.mjs [--arch x64|arm64|x86] [--out-dir path]
 */
import { createHash } from "node:crypto";
import { existsSync, mkdirSync, readFileSync, renameSync, unlinkSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { execFileSync } from "node:child_process";

const __dirname = dirname(fileURLToPath(import.meta.url));
const ROOT = resolve(__dirname, "..");
const MANIFEST_PATH = join(ROOT, "third_party/conpty/manifest.json");

function sha256(buf) {
  return createHash("sha256").update(buf).digest("hex");
}

function parseArgs(argv) {
  let arch = process.env.RXTERM_CONPTY_ARCH || "x64";
  let outDir = null;
  for (let i = 2; i < argv.length; i++) {
    const a = argv[i];
    if (a === "--arch") arch = argv[++i];
    else if (a === "--out-dir") outDir = argv[++i];
    else if (a === "--help" || a === "-h") {
      console.log("Usage: node scripts/fetch-conpty.mjs [--arch x64|arm64|x86] [--out-dir path]");
      process.exit(0);
    } else {
      throw new Error(`Unknown argument: ${a}`);
    }
  }
  return { arch, outDir };
}

async function download(url) {
  const res = await fetch(url);
  if (!res.ok) throw new Error(`GET ${url} → ${res.status}`);
  return Buffer.from(await res.arrayBuffer());
}

async function extractFiles(nupkgBuf, entries, destDir) {
  const tmp = join(destDir, ".nupkg.tmp.zip");
  mkdirSync(destDir, { recursive: true });
  writeFileSync(tmp, nupkgBuf);

  const list = execFileSync("unzip", ["-l", tmp], { encoding: "utf8" });
  for (const name of Object.keys(entries)) {
    if (!list.includes(name)) {
      throw new Error(`nupkg missing entry: ${name}`);
    }
  }
  for (const [name, destName] of Object.entries(entries)) {
    execFileSync("unzip", ["-o", "-j", tmp, name, "-d", destDir], { stdio: "pipe" });
    const extractedBase = name.split("/").pop();
    const from = join(destDir, extractedBase);
    const to = join(destDir, destName);
    if (from !== to) {
      if (existsSync(to)) unlinkSync(to);
      renameSync(from, to);
    }
  }
  unlinkSync(tmp);
}

async function main() {
  const { arch, outDir: outDirArg } = parseArgs(process.argv);
  const manifest = JSON.parse(readFileSync(MANIFEST_PATH, "utf8"));
  const artifacts = manifest.artifacts[arch];
  if (!artifacts) {
    throw new Error(
      `Unsupported arch "${arch}". Expected: ${Object.keys(manifest.artifacts).join(", ")}`,
    );
  }

  const outDir = resolve(outDirArg || join(ROOT, "third_party/conpty/out", arch));
  mkdirSync(outDir, { recursive: true });

  console.log(`Fetching ${manifest.packageId} ${manifest.version} (${arch})…`);
  const nupkg = await download(manifest.nupkgUrl);
  const nupkgHash = sha256(nupkg);
  if (nupkgHash !== manifest.nupkgSha256) {
    throw new Error(
      `nupkg SHA-256 mismatch\n  expected: ${manifest.nupkgSha256}\n  actual:   ${nupkgHash}`,
    );
  }
  console.log(`nupkg SHA-256 ok (${nupkgHash})`);

  const entries = {};
  for (const [fileName, meta] of Object.entries(artifacts)) {
    entries[meta.nupkgPath] = fileName;
  }
  await extractFiles(nupkg, entries, outDir);

  for (const [fileName, meta] of Object.entries(artifacts)) {
    const path = join(outDir, fileName);
    if (!existsSync(path)) throw new Error(`Missing extracted file: ${path}`);
    const hash = sha256(readFileSync(path));
    if (hash !== meta.sha256) {
      throw new Error(
        `${fileName} SHA-256 mismatch\n  expected: ${meta.sha256}\n  actual:   ${hash}`,
      );
    }
    console.log(`${fileName} SHA-256 ok (${hash})`);
  }

  writeFileSync(
    join(outDir, "VERSION"),
    `${manifest.packageId} ${manifest.version}\narch=${arch}\n`,
  );
  console.log(`Wrote verified ConPTY binaries to ${outDir}`);
}

main().catch((err) => {
  console.error(err instanceof Error ? err.message : err);
  process.exit(1);
});
