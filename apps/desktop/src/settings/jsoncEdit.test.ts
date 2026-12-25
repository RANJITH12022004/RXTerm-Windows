import { describe, expect, it } from "vitest";
import { parseSettingsJsonc, setJsoncPath, setJsoncPaths } from "./jsoncEdit";

const SAMPLE = `{
  // Appearance
  "schemaVersion": 1,
  "appearance": {
    /* follow OS by default */
    "theme": "system",
    "opacity": 1.0
  },
  "terminal": {
    "exitBehavior": "keepOpen", // keep pane after exit
    "scrollback": 10000
  }
}
`;

describe("jsoncEdit", () => {
  it("parses JSONC with comments", () => {
    const { value, errors } = parseSettingsJsonc(SAMPLE);
    expect(errors).toEqual([]);
    expect(value).toMatchObject({
      schemaVersion: 1,
      appearance: { theme: "system" },
      terminal: { exitBehavior: "keepOpen" },
    });
  });

  it("preserves comments and surrounding formatting when updating a value", () => {
    const next = setJsoncPath(SAMPLE, ["appearance", "theme"], "dark");
    expect(next).toContain("// Appearance");
    expect(next).toContain("/* follow OS by default */");
    expect(next).toContain("// keep pane after exit");
    expect(next).toContain('"theme": "dark"');
    expect(next).not.toContain('"theme": "system"');

    const { value, errors } = parseSettingsJsonc(next);
    expect(errors).toEqual([]);
    expect(value).toMatchObject({
      appearance: { theme: "dark", opacity: 1.0 },
      terminal: { exitBehavior: "keepOpen", scrollback: 10000 },
    });
  });

  it("inserts a missing nested key without wiping comments", () => {
    const next = setJsoncPath(SAMPLE, ["terminal", "bell"], "visual");
    expect(next).toContain("// Appearance");
    expect(next).toContain('"bell": "visual"');
    const { value } = parseSettingsJsonc(next);
    expect(value).toMatchObject({
      terminal: { bell: "visual", exitBehavior: "keepOpen" },
    });
  });

  it("applies multiple UI edits while keeping comments", () => {
    const next = setJsoncPaths(SAMPLE, [
      { path: ["appearance", "theme"], value: "light" },
      { path: ["terminal", "exitBehavior"], value: "closeOnSuccess" },
      { path: ["font", "size"], value: 16 },
    ]);
    expect(next).toContain("// Appearance");
    expect(next).toContain("/* follow OS by default */");
    expect(next).toContain("// keep pane after exit");
    const { value, errors } = parseSettingsJsonc(next);
    expect(errors).toEqual([]);
    expect(value).toMatchObject({
      appearance: { theme: "light" },
      terminal: { exitBehavior: "closeOnSuccess" },
      font: { size: 16 },
    });
  });

  it("can remove a key via undefined", () => {
    const next = setJsoncPath(SAMPLE, ["appearance", "opacity"], undefined);
    expect(next).toContain("// Appearance");
    expect(next).not.toContain('"opacity"');
  });
});
