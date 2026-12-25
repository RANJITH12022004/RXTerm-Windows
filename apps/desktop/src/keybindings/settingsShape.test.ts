import { describe, expect, it } from "vitest";
import { isKeybindingEntry, parseKeybindingsSetting } from "./settingsShape";

describe("keybindings settings shape (WT-style array)", () => {
  it("accepts { keys, command, args? } entries", () => {
    expect(
      isKeybindingEntry({
        keys: "ctrl+shift+f",
        command: "search",
      }),
    ).toBe(true);
    expect(
      isKeybindingEntry({
        keys: ["ctrl+alt+left", "ctrl+alt+right"],
        command: "focusLeft",
        args: { direction: "left" },
      }),
    ).toBe(true);
  });

  it("rejects map-shaped or invalid entries", () => {
    expect(isKeybindingEntry({ search: "ctrl+shift+f" })).toBe(false);
    expect(isKeybindingEntry({ keys: 1, command: "search" })).toBe(false);
    expect(isKeybindingEntry({ keys: "ctrl+t" })).toBe(false);
  });

  it("parses an array and drops invalid rows", () => {
    const parsed = parseKeybindingsSetting([
      { keys: "ctrl+shift+t", command: "newTab" },
      { bad: true },
      { keys: ["ctrl+alt+up"], command: "focusUp" },
    ]);
    expect(parsed).toEqual([
      { keys: "ctrl+shift+t", command: "newTab" },
      { keys: ["ctrl+alt+up"], command: "focusUp" },
    ]);
  });

  it("returns [] for non-arrays (legacy map is ignored)", () => {
    expect(parseKeybindingsSetting({ newTab: "ctrl+shift+t" })).toEqual([]);
  });
});
