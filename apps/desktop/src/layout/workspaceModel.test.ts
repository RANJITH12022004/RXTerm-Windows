import { describe, expect, it } from "vitest";
import { autoPaneTitle, splitLeaf, createLeaf, wslShellLabel } from "./splitModel";
import {
  addTab,
  closePane,
  closeTab,
  collectWindowTitles,
  createWorkspace,
  uniquifyInWindow,
} from "./workspaceModel";

describe("workspaceModel", () => {
  it("closes the window when the last tab is closed", () => {
    const ws = createWorkspace("pwsh", "pwsh", "C:\\Users\\ranjith\\api");
    expect(closeTab(ws, ws.activeTabId)).toEqual({ kind: "close-window" });
  });

  it("keeps the window when a non-last tab is closed", () => {
    let ws = createWorkspace("pwsh", "pwsh", "C:\\a");
    ws = addTab(ws, "pwsh", "pwsh", "C:\\b");
    expect(ws.tabs).toHaveLength(2);
    const firstId = ws.tabs[0]!.id;
    const result = closeTab(ws, firstId);
    expect(result.kind).toBe("updated");
    if (result.kind === "updated") {
      expect(result.workspace.tabs).toHaveLength(1);
      expect(result.workspace.tabs[0]!.root.kind).toBe("leaf");
    }
  });

  it("numbers duplicate pane names per window across tabs", () => {
    let ws = createWorkspace("pwsh", "pwsh", "C:\\Users\\ranjith\\api");
    expect(ws.tabs[0]!.root.kind).toBe("leaf");
    if (ws.tabs[0]!.root.kind === "leaf") {
      expect(ws.tabs[0]!.root.session.title).toBe("pwsh · api");
    }
    ws = addTab(ws, "pwsh", "pwsh", "C:\\Users\\ranjith\\api");
    expect(ws.tabs[1]!.root.kind).toBe("leaf");
    if (ws.tabs[1]!.root.kind === "leaf") {
      expect(ws.tabs[1]!.root.session.title).toBe("pwsh · api (2)");
    }
    const titles = collectWindowTitles(ws);
    expect(titles).toEqual(["pwsh · api", "pwsh · api (2)"]);
    expect(uniquifyInWindow(ws, "pwsh · api")).toBe("pwsh · api (3)");
  });

  it("closing the last pane in the last tab closes the window", () => {
    const ws = createWorkspace("bash", "bash", "/home");
    const tab = ws.tabs[0]!;
    const paneId = tab.activePaneId;
    expect(closePane(ws, tab.id, paneId)).toEqual({ kind: "close-window" });
  });

  it("closing one pane of a split keeps the tab", () => {
    let ws = createWorkspace("bash", "bash", "/home");
    const tab = ws.tabs[0]!;
    const a = tab.root;
    expect(a.kind).toBe("leaf");
    if (a.kind !== "leaf") return;
    const b = createLeaf("bash", "bash", "/tmp", undefined, {
      existingTitles: collectWindowTitles(ws),
    });
    const root = splitLeaf(a, a.id, "row", b);
    ws = {
      ...ws,
      tabs: [{ ...tab, root, activePaneId: b.id }],
    };
    const result = closePane(ws, tab.id, a.id);
    expect(result.kind).toBe("updated");
    if (result.kind === "updated") {
      expect(result.workspace.tabs).toHaveLength(1);
      expect(result.workspace.tabs[0]!.root.kind).toBe("leaf");
    }
  });
});

describe("wsl shell label", () => {
  it("uses the distro name as the shell label", () => {
    expect(wslShellLabel("Ubuntu")).toBe("Ubuntu");
    expect(autoPaneTitle(wslShellLabel("Ubuntu"), "/home/user/api")).toBe("Ubuntu · api");
    expect(autoPaneTitle(wslShellLabel("Debian"), "/home/user")).toBe("Debian · user");
  });
});
