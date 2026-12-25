import { describe, expect, it } from "vitest";
import {
  autoPaneTitle,
  countLeaves,
  createLeaf,
  createTab,
  splitLeaf,
  updateLeafCwd,
} from "./splitModel";

describe("splitModel", () => {
  it("auto-names panes from shell and cwd", () => {
    expect(autoPaneTitle("pwsh", "C:\\Users\\ranjith\\proj")).toBe("pwsh — proj");
    expect(autoPaneTitle("zsh", "/tmp")).toBe("zsh — tmp");
    expect(autoPaneTitle("bash")).toBe("bash");
  });

  it("allows nested splits", () => {
    const a = createLeaf("default", "bash", "/home");
    const tab = createTab(a);
    const b = createLeaf("default", "bash", "/tmp");
    let root = splitLeaf(tab.root, a.id, "row", b);
    expect(countLeaves(root)).toBe(2);

    const c = createLeaf("default", "zsh", "/var");
    root = splitLeaf(root, b.id, "column", c);
    expect(countLeaves(root)).toBe(3);
    expect(root.kind).toBe("split");
  });

  it("updates title when cwd changes", () => {
    const leaf = createLeaf("default", "pwsh", "C:\\old");
    const next = updateLeafCwd(leaf, leaf.id, "C:\\Users\\ranjith\\src");
    expect(next.kind).toBe("leaf");
    if (next.kind === "leaf") {
      expect(next.session.title).toBe("pwsh — src");
    }
  });
});
