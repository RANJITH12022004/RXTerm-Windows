import { readFileSync } from "node:fs";
import { createRequire } from "node:module";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { describe, expect, it } from "vitest";

const root = join(dirname(fileURLToPath(import.meta.url)), "../../../../");
const schemaPath = join(root, "spec/settings-1.schema.json");
const require = createRequire(join(root, "apps/desktop/package.json"));
const { default: Ajv2020 } = require("ajv/dist/2020.js") as {
  default: new (opts?: object) => {
    compile: (schema: object) => ((data: unknown) => boolean) & { errors?: unknown };
  };
};

describe("settings-1.schema.json keybindings", () => {
  const schema = JSON.parse(readFileSync(schemaPath, "utf8")) as object;
  const ajv = new Ajv2020({ allErrors: true, strict: false });
  const validate = ajv.compile(schema);

  it("accepts WT-style keybindings array", () => {
    const ok = validate({
      schemaVersion: 1,
      appearance: { theme: "system" },
      terminal: { exitBehavior: "keepOpen" },
      keybindings: [
        { keys: "ctrl+shift+f", command: "search" },
        { keys: ["ctrl+alt+left"], command: "focusLeft" },
        { keys: "ctrl+shift+t", command: "newTab", args: { profileId: "pwsh" } },
      ],
    });
    expect(ok, JSON.stringify(validate.errors)).toBe(true);
  });

  it("rejects map-shaped keybindings", () => {
    const ok = validate({
      schemaVersion: 1,
      keybindings: { newTab: "ctrl+shift+t" },
    });
    expect(ok).toBe(false);
  });
});
