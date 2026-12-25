import { describe, expect, it } from "vitest";
import { chordMatches, defaultBindings, detectPlatform, matchAction } from "./defaults";

describe("keybinding defaults", () => {
  it("detects macOS", () => {
    expect(detectPlatform("MacIntel", "Macintosh")).toBe("macos");
    expect(detectPlatform("Win32", "Windows")).toBe("windows");
    expect(detectPlatform("Linux x86_64", "Linux")).toBe("linux");
  });

  it("uses Cmd on macOS and leaves plain Ctrl for the shell", () => {
    const bindings = defaultBindings("macos");
    expect(bindings.newTab[0]).toMatchObject({ code: "KeyT", meta: true });
    expect(bindings.closePane[0]).toMatchObject({ code: "KeyW", meta: true });
    expect(bindings.search[0]).toMatchObject({ code: "KeyF", meta: true });
    expect(bindings.splitRight[0]).toMatchObject({ code: "KeyD", meta: true });
    expect(bindings.splitDown[0]).toMatchObject({ code: "KeyD", meta: true, shift: true });

    const ctrlW = {
      code: "KeyW",
      ctrlKey: true,
      shiftKey: false,
      altKey: false,
      metaKey: false,
    };
    expect(matchAction(ctrlW, "macos")).toBeNull();
    expect(chordMatches(ctrlW, { code: "KeyW", meta: true }, "macos")).toBe(false);
  });

  it("uses Ctrl+Shift on Windows/Linux so plain Ctrl+W reaches the shell", () => {
    expect(
      matchAction(
        { code: "KeyW", ctrlKey: true, shiftKey: false, altKey: false, metaKey: false },
        "windows",
      ),
    ).toBeNull();
    expect(
      matchAction(
        { code: "KeyW", ctrlKey: true, shiftKey: true, altKey: false, metaKey: false },
        "windows",
      ),
    ).toBe("closePane");
  });

  it("opens search with Ctrl+Shift+F / Cmd+F", () => {
    expect(
      matchAction(
        { code: "KeyF", ctrlKey: true, shiftKey: true, altKey: false, metaKey: false },
        "windows",
      ),
    ).toBe("search");
    expect(
      matchAction(
        { code: "KeyF", ctrlKey: false, shiftKey: false, altKey: false, metaKey: true },
        "macos",
      ),
    ).toBe("search");
  });

  it("splits with Alt+Shift+=/- on Windows and Cmd+D / Cmd+Shift+D on macOS", () => {
    expect(
      matchAction(
        { code: "Equal", ctrlKey: false, shiftKey: true, altKey: true, metaKey: false },
        "windows",
      ),
    ).toBe("splitRight");
    expect(
      matchAction(
        { code: "Minus", ctrlKey: false, shiftKey: true, altKey: true, metaKey: false },
        "linux",
      ),
    ).toBe("splitDown");
    expect(
      matchAction(
        { code: "KeyD", ctrlKey: false, shiftKey: false, altKey: false, metaKey: true },
        "macos",
      ),
    ).toBe("splitRight");
    expect(
      matchAction(
        { code: "KeyD", ctrlKey: false, shiftKey: true, altKey: false, metaKey: true },
        "macos",
      ),
    ).toBe("splitDown");
  });

  it("moves focus with Ctrl+Alt+Arrow on Win/Linux (Alt+Arrow passes through)", () => {
    expect(
      matchAction(
        { code: "ArrowLeft", ctrlKey: false, shiftKey: false, altKey: true, metaKey: false },
        "windows",
      ),
    ).toBeNull();
    expect(
      matchAction(
        { code: "ArrowLeft", ctrlKey: true, shiftKey: false, altKey: true, metaKey: false },
        "windows",
      ),
    ).toBe("focusLeft");
    expect(
      matchAction(
        { code: "ArrowRight", ctrlKey: true, shiftKey: true, altKey: true, metaKey: false },
        "linux",
      ),
    ).toBe("resizeRight");
  });

  it("moves focus with Cmd+Option+Arrow and resizes with Cmd+Ctrl+Arrow on macOS", () => {
    expect(
      matchAction(
        { code: "ArrowLeft", ctrlKey: false, shiftKey: false, altKey: true, metaKey: true },
        "macos",
      ),
    ).toBe("focusLeft");
    expect(
      matchAction(
        { code: "ArrowUp", ctrlKey: true, shiftKey: false, altKey: false, metaKey: true },
        "macos",
      ),
    ).toBe("resizeUp");
  });
});
