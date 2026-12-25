import { describe, expect, it } from "vitest";
import {
  autoPaneTitle,
  countLeaves,
  createLeaf,
  createTab,
  cwdBasename,
  removeLeaf,
  renameLeaf,
  splitLeaf,
  uniquifyPaneName,
  updateLeafCwd,
  wslShellLabel,
} from "./splitModel";

describe("splitModel", () => {
  it("auto-names panes as shell · cwd basename (home → ~)", () => {
    expect(autoPaneTitle("pwsh", "C:\\Users\\ranjith\\RXTerm")).toBe("pwsh · RXTerm");
    expect(autoPaneTitle("zsh", "/tmp")).toBe("zsh · tmp");
    expect(autoPaneTitle("bash")).toBe("bash");
    expect(cwdBasename("/Users/ranjith", "/Users/ranjith")).toBe("~");
    expect(autoPaneTitle("pwsh", "C:\\Users\\ranjith", "C:\\Users\\ranjith")).toBe("pwsh · ~");
  });

  it("uses the WSL distro name as the shell label", () => {
    expect(wslShellLabel("Ubuntu")).toBe("Ubuntu");
    expect(autoPaneTitle(wslShellLabel("Ubuntu"), "/home/user/api")).toBe("Ubuntu · api");
  });

  it("deduplicates pane names", () => {
    expect(uniquifyPaneName("pwsh · RXTerm", [])).toBe("pwsh · RXTerm");
    expect(uniquifyPaneName("pwsh · RXTerm", ["pwsh · RXTerm"])).toBe("pwsh · RXTerm (2)");
    expect(
      uniquifyPaneName("pwsh · RXTerm", ["pwsh · RXTerm", "pwsh · RXTerm (2)"]),
    ).toBe("pwsh · RXTerm (3)");
  });

  it("removes a leaf and flattens a single-child split", () => {
    const a = createLeaf("default", "bash", "/home");
    const b = createLeaf("default", "bash", "/tmp", undefined, {
      existingTitles: [a.session.title],
    });
    const split = splitLeaf(a, a.id, "row", b);
    const next = removeLeaf(split, a.id);
    expect(next?.kind).toBe("leaf");
    if (next?.kind === "leaf") expect(next.id).toBe(b.id);
  });

  it("keeps a user rename stuck when cwd updates", () => {
    const leaf = createLeaf("default", "pwsh", "C:\\old");
    let root = renameLeaf(leaf, leaf.id, "Work");
    root = updateLeafCwd(root, leaf.id, "C:\\Users\\ranjith\\src");
    expect(root.kind).toBe("leaf");
    if (root.kind === "leaf") {
      expect(root.session.customName).toBe("Work");
      expect(root.session.title).toBe("Work");
      expect(root.session.cwd).toBe("C:\\Users\\ranjith\\src");
    }
  });

  it("does not refresh auto name on cwd change by default (M1)", () => {
    const leaf = createLeaf("default", "pwsh", "C:\\old");
    const next = updateLeafCwd(leaf, leaf.id, "C:\\Users\\ranjith\\src");
    expect(next.kind).toBe("leaf");
    if (next.kind === "leaf") {
      expect(next.session.title).toBe("pwsh · old");
      expect(next.session.cwd).toBe("C:\\Users\\ranjith\\src");
    }
  });

  it("allows nested splits", () => {
    const a = createLeaf("default", "bash", "/home");
    const tab = createTab(a);
    const b = createLeaf("default", "bash", "/tmp", undefined, {
      existingTitles: [a.session.title],
    });
    let root = splitLeaf(tab.root, a.id, "row", b);
    expect(countLeaves(root)).toBe(2);

    const c = createLeaf("default", "zsh", "/var");
    root = splitLeaf(root, b.id, "column", c);
    expect(countLeaves(root)).toBe(3);
    expect(root.kind).toBe("split");
  });
});
