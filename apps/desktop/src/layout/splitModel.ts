/**
 * Nested split tree + pane auto-naming (shell + cwd).
 */

export type PaneId = string;
export type TabId = string;

export interface SessionRef {
  sessionId: string;
  profileId: string;
  /** Auto title: shell name + cwd when known. */
  title: string;
  shellName: string;
  cwd?: string;
  state: "spawning" | "running" | "exited" | "failed";
  exitCode?: number;
}

export interface LeafPane {
  kind: "leaf";
  id: PaneId;
  session: SessionRef;
}

export interface SplitPane {
  kind: "split";
  id: PaneId;
  direction: "row" | "column";
  children: PaneNode[];
  sizes: number[];
}

export type PaneNode = LeafPane | SplitPane;

export interface Tab {
  id: TabId;
  title: string;
  customTitle?: string;
  root: PaneNode;
  activePaneId: PaneId;
  zoomedPaneId?: PaneId;
}

let seq = 0;
export function nextId(prefix: string): string {
  seq += 1;
  return `${prefix}-${seq}`;
}

/** Auto-name panes from shell + cwd (QA). */
export function autoPaneTitle(shellName: string, cwd?: string): string {
  const shell = shellName.trim() || "shell";
  if (!cwd) return shell;
  const short = cwd.replace(/\\/g, "/");
  const base = short.split("/").filter(Boolean).pop() ?? short;
  return `${shell} — ${base}`;
}

export function createLeaf(
  profileId: string,
  shellName: string,
  cwd?: string,
  sessionId = nextId("sess"),
): LeafPane {
  return {
    kind: "leaf",
    id: nextId("pane"),
    session: {
      sessionId,
      profileId,
      shellName,
      cwd,
      title: autoPaneTitle(shellName, cwd),
      state: "spawning",
    },
  };
}

export function createTab(leaf: LeafPane): Tab {
  return {
    id: nextId("tab"),
    title: leaf.session.title,
    root: leaf,
    activePaneId: leaf.id,
  };
}

function replaceNode(root: PaneNode, targetId: PaneId, next: PaneNode): PaneNode {
  if (root.id === targetId) return next;
  if (root.kind === "leaf") return root;
  return {
    ...root,
    children: root.children.map((c) => replaceNode(c, targetId, next)),
  };
}

function findLeaf(root: PaneNode, id: PaneId): LeafPane | null {
  if (root.kind === "leaf") return root.id === id ? root : null;
  for (const child of root.children) {
    const found = findLeaf(child, id);
    if (found) return found;
  }
  return null;
}

/** Split a leaf; nest or flatten when parent has the same direction. */
export function splitLeaf(
  root: PaneNode,
  leafId: PaneId,
  direction: "row" | "column",
  newLeaf: LeafPane,
): PaneNode {
  const target = findLeaf(root, leafId);
  if (!target) return root;

  const insert = (node: PaneNode): PaneNode => {
    if (node.kind === "leaf") {
      if (node.id !== leafId) return node;
      return {
        kind: "split",
        id: nextId("split"),
        direction,
        children: [node, newLeaf],
        sizes: [0.5, 0.5],
      };
    }

    // Same-direction parent: insert as sibling (keep tree flat).
    const childIndex = node.children.findIndex((c) => c.kind === "leaf" && c.id === leafId);
    if (childIndex >= 0 && node.direction === direction) {
      const children = [...node.children];
      children.splice(childIndex + 1, 0, newLeaf);
      const sizes = children.map(() => 1 / children.length);
      return { ...node, children, sizes };
    }

    return {
      ...node,
      children: node.children.map(insert),
    };
  };

  return insert(root);
}

export function updateLeafCwd(root: PaneNode, leafId: PaneId, cwd: string): PaneNode {
  const leaf = findLeaf(root, leafId);
  if (!leaf) return root;
  const next: LeafPane = {
    ...leaf,
    session: {
      ...leaf.session,
      cwd,
      title: autoPaneTitle(leaf.session.shellName, cwd),
    },
  };
  return replaceNode(root, leafId, next);
}

export function countLeaves(root: PaneNode): number {
  if (root.kind === "leaf") return 1;
  return root.children.reduce((n, c) => n + countLeaves(c), 0);
}
