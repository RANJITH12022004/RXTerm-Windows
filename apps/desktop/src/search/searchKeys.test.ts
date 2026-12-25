import { describe, expect, it } from "vitest";
import { matchSearchBarKey } from "./searchKeys";

describe("search bar keys", () => {
  it("maps Enter / Shift+Enter / Esc", () => {
    expect(
      matchSearchBarKey({
        code: "Enter",
        key: "Enter",
        shiftKey: false,
        ctrlKey: false,
        altKey: false,
        metaKey: false,
      }),
    ).toBe("next");
    expect(
      matchSearchBarKey({
        code: "Enter",
        key: "Enter",
        shiftKey: true,
        ctrlKey: false,
        altKey: false,
        metaKey: false,
      }),
    ).toBe("prev");
    expect(
      matchSearchBarKey({
        code: "Escape",
        key: "Escape",
        shiftKey: false,
        ctrlKey: false,
        altKey: false,
        metaKey: false,
      }),
    ).toBe("close");
  });

  it("accepts F3 aliases", () => {
    expect(
      matchSearchBarKey({
        code: "F3",
        key: "F3",
        shiftKey: false,
        ctrlKey: false,
        altKey: false,
        metaKey: false,
      }),
    ).toBe("next");
    expect(
      matchSearchBarKey({
        code: "F3",
        key: "F3",
        shiftKey: true,
        ctrlKey: false,
        altKey: false,
        metaKey: false,
      }),
    ).toBe("prev");
  });
});
