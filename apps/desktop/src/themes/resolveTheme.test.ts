import { describe, expect, it } from "vitest";
import {
  DEFAULT_THEME_MODE,
  parseThemeMode,
  resolveScheme,
  resolveTheme,
} from "./resolveTheme";

describe("theme resolve", () => {
  it("defaults to follow-OS (system)", () => {
    expect(DEFAULT_THEME_MODE).toBe("system");
    expect(parseThemeMode(undefined)).toBe("system");
    expect(parseThemeMode("nope")).toBe("system");
  });

  it("resolves dark / light / system", () => {
    expect(resolveScheme("dark", false)).toBe("dark");
    expect(resolveScheme("light", true)).toBe("light");
    expect(resolveScheme("system", true)).toBe("dark");
    expect(resolveScheme("system", false)).toBe("light");
  });

  it("maps modes to built-in palettes", () => {
    expect(resolveTheme("dark").paletteId).toBe("rx-dark");
    expect(resolveTheme("light").paletteId).toBe("rx-light");
    expect(resolveTheme("system", true).paletteId).toBe("rx-dark");
    expect(resolveTheme("system", false).paletteId).toBe("rx-light");
  });
});
