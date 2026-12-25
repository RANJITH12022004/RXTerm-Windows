/**
 * T01: pinned @xterm packages are declared and resolvable.
 * Browser-only addons (webgl/canvas) are not constructed under jsdom.
 */
import { createRequire } from "node:module";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { describe, expect, it } from "vitest";
import { Terminal } from "@xterm/xterm";
import { FitAddon } from "@xterm/addon-fit";
import { SearchAddon } from "@xterm/addon-search";
import { WebLinksAddon } from "@xterm/addon-web-links";
import { UnicodeGraphemesAddon } from "@xterm/addon-unicode-graphemes";
import { ClipboardAddon } from "@xterm/addon-clipboard";

const require = createRequire(import.meta.url);
const desktopRoot = join(dirname(fileURLToPath(import.meta.url)), "..", "..");
const pkg = JSON.parse(readFileSync(join(desktopRoot, "package.json"), "utf8"));

const pinnedRuntime = [
  "@xterm/xterm",
  "@xterm/addon-fit",
  "@xterm/addon-web-links",
  "@xterm/addon-webgl",
  "@xterm/addon-canvas",
  "@xterm/addon-search",
  "@xterm/addon-unicode-graphemes",
  "@xterm/addon-clipboard",
] as const;

const pinnedDev = ["@xterm/headless"] as const;

describe("xterm M1 dependency pins", () => {
  it("pins expected package versions in package.json", () => {
    expect(pkg.dependencies["@xterm/xterm"]).toBe("5.5.0");
    expect(pkg.dependencies["@xterm/addon-webgl"]).toBe("0.18.0");
    expect(pkg.dependencies["@xterm/addon-canvas"]).toBe("0.7.0");
    expect(pkg.dependencies["@xterm/addon-search"]).toBe("0.15.0");
    expect(pkg.dependencies["@xterm/addon-unicode-graphemes"]).toBe("0.4.0");
    expect(pkg.dependencies["@xterm/addon-clipboard"]).toBe("0.1.0");
    expect(pkg.devDependencies["@xterm/headless"]).toBe("5.5.0");
  });

  it("resolves every pinned package from node_modules", () => {
    for (const name of [...pinnedRuntime, ...pinnedDev]) {
      expect(() => require.resolve(name)).not.toThrow();
    }
  });

  it("constructs Terminal and jsdom-safe addons", () => {
    const term = new Terminal({ scrollback: 1000, allowProposedApi: true });
    expect(term).toBeTruthy();
    expect(() => new FitAddon()).not.toThrow();
    expect(() => new SearchAddon()).not.toThrow();
    expect(() => new WebLinksAddon()).not.toThrow();
    expect(() => new UnicodeGraphemesAddon()).not.toThrow();
    expect(() => new ClipboardAddon()).not.toThrow();
    term.dispose();
  });
});
