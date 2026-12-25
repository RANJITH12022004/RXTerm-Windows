import { describe, expect, it } from "vitest";
import { attachRenderer } from "./renderer";
import type { Terminal } from "@xterm/xterm";

describe("attachRenderer", () => {
  it("attaches DOM renderer when forced", async () => {
    const term = { loadAddon: () => undefined } as unknown as Terminal;
    const handle = await attachRenderer(term, "dom");
    expect(handle.kind).toBe("dom");
    handle.dispose();
  });
});
