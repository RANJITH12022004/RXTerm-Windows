import { describe, expect, it } from "vitest";
import { chordMatches, defaultBindings, detectPlatform, matchAction } from "./defaults";

describe("keybinding defaults", () => {
  it("detects macOS", () => {
    expect(detectPlatform("MacIntel", "Macintosh")).toBe("macos");
    expect(detectPlatform("Win32", "Windows")).toBe("windows");
    expect(detectPlatform("Linux x86_64", "Linux")).toBe("linux");
  });

  it("uses Cmd on macOS and leaves Ctrl for the shell", () => {
    const bindings = defaultBindings("macos");
    expect(bindings.newTab[0]).toMatchObject({ code: "KeyT", meta: true });
    expect(bindings.closePane[0]).toMatchObject({ code: "KeyW", meta: true });

    const ctrlW = {
      code: "KeyW",
      ctrlKey: true,
      shiftKey: false,
      altKey: false,
      metaKey: false,
    };
    expect(matchAction(ctrlW, "macos")).toBeNull();
    expect(
      chordMatches(ctrlW, { code: "KeyW", meta: true }, "macos"),
    ).toBe(false);
  });

  it("uses Ctrl+Shift on Windows/Linux so plain Ctrl+W reaches the shell", () => {
    expect(matchAction(
      { code: "KeyW", ctrlKey: true, shiftKey: false, altKey: false, metaKey: false },
      "windows",
    )).toBeNull();
    expect(matchAction(
      { code: "KeyW", ctrlKey: true, shiftKey: true, altKey: false, metaKey: false },
      "windows",
    )).toBe("closePane");
  });
});
