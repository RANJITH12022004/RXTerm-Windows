/**
 * Window-scoped workspace: tabs + last-tab-closes-window.
 *
 * Duplicate pane names are numbered **per window** (across all tabs), not per tab.
 */

import {
  type PaneId,
  type PaneNode,
  type Tab,
  type TabId,
  countLeaves,
  createLeaf,
  createTab,
  nextId,
  removeLeaf,
  uniquifyPaneName,
} from "./splitModel";

export interface Workspace {
  tabs: Tab[];
  activeTabId: TabId;
}

export type CloseTabResult =
  | { kind: "updated"; workspace: Workspace }
  | { kind: "close-window" };

/** Collect display titles for every leaf in the window (all tabs). */
export function collectWindowTitles(workspace: Workspace, exceptPaneId?: PaneId): string[] {
  const out: string[] = [];
  for (const tab of workspace.tabs) {
    collectLeafTitles(tab.root, out, exceptPaneId);
  }
  return out;
}

function collectLeafTitles(root: PaneNode, out: string[], exceptPaneId?: PaneId): void {
  if (root.kind === "leaf") {
    if (root.id !== exceptPaneId) out.push(root.session.title);
    return;
  }
  for (const child of root.children) collectLeafTitles(child, out, exceptPaneId);
}

/** Uniquify a pane auto-name against every pane currently open in the window. */
export function uniquifyInWindow(
  workspace: Workspace,
  base: string,
  exceptPaneId?: PaneId,
): string {
  return uniquifyPaneName(base, collectWindowTitles(workspace, exceptPaneId));
}

export function createWorkspace(
  profileId: string,
  shellName: string,
  cwd?: string,
  opts?: { home?: string },
): Workspace {
  const leaf = createLeaf(profileId, shellName, cwd, undefined, {
    home: opts?.home,
    existingTitles: [],
  });
  const tab = createTab(leaf);
  return { tabs: [tab], activeTabId: tab.id };
}

export function addTab(
  workspace: Workspace,
  profileId: string,
  shellName: string,
  cwd?: string,
  opts?: { home?: string },
): Workspace {
  const leaf = createLeaf(profileId, shellName, cwd, undefined, {
    home: opts?.home,
    existingTitles: collectWindowTitles(workspace),
  });
  const tab = createTab(leaf);
  return {
    tabs: [...workspace.tabs, tab],
    activeTabId: tab.id,
  };
}

/**
 * Close a tab. Closing the **last** tab closes the window (M1 ruling).
 */
export function closeTab(workspace: Workspace, tabId: TabId): CloseTabResult {
  if (workspace.tabs.length <= 1) {
    return { kind: "close-window" };
  }
  const index = workspace.tabs.findIndex((t) => t.id === tabId);
  if (index < 0) {
    return { kind: "updated", workspace };
  }
  const tabs = workspace.tabs.filter((t) => t.id !== tabId);
  let activeTabId = workspace.activeTabId;
  if (activeTabId === tabId) {
    const fallback = tabs[Math.min(index, tabs.length - 1)];
    activeTabId = fallback?.id ?? tabs[0]!.id;
  }
  return { kind: "updated", workspace: { tabs, activeTabId } };
}

/**
 * Remove a leaf pane. If it was the last pane in the tab, close the tab;
 * if that was the last tab, close the window.
 */
export function closePane(workspace: Workspace, tabId: TabId, paneId: PaneId): CloseTabResult {
  const tabIndex = workspace.tabs.findIndex((t) => t.id === tabId);
  if (tabIndex < 0) return { kind: "updated", workspace };
  const tab = workspace.tabs[tabIndex]!;
  const nextRoot = removeLeaf(tab.root, paneId);
  if (!nextRoot || countLeaves(nextRoot) === 0) {
    return closeTab(workspace, tabId);
  }
  const tabs = workspace.tabs.map((t, i) =>
    i === tabIndex
      ? {
          ...t,
          root: nextRoot,
          activePaneId: t.activePaneId === paneId ? firstLeafId(nextRoot) : t.activePaneId,
          zoomedPaneId: t.zoomedPaneId === paneId ? undefined : t.zoomedPaneId,
        }
      : t,
  );
  return { kind: "updated", workspace: { ...workspace, tabs } };
}

function firstLeafId(root: PaneNode): PaneId {
  if (root.kind === "leaf") return root.id;
  return firstLeafId(root.children[0]!);
}

/** Stable id helper re-export for callers that only import workspace. */
export { nextId };
