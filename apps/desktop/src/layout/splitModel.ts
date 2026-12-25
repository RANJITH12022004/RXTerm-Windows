/**
 * Nested split tree + pane auto-naming (shell + cwd).
 *
 * Display form: "<shell> · <cwd basename>" (home → "~").
 * For WSL profiles, `shell` is the distro name (e.g. "Ubuntu · api").
 * Duplicates get " (2)", " (3)" numbered **per window** (see workspaceModel).
 * A user rename sticks. M1 names use the starting cwd; live updates on cd arrive in M2.
 */

export type PaneId = string;
export type TabId = string;

export interface SessionRef {
  sessionId: string;
  profileId: string;
  /** Display title (customName if renamed, else autoName). */
  title: string;
  /** Auto-generated name from shell + starting cwd. */
  autoName: string;
  /** User override; when set, title sticks across cwd changes. */
  customName?: string;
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

/** Basename for pane titles; home directory shows as "~". */
export function cwdBasename(cwd: string, home?: string): string {
  const norm = cwd.replace(/\\/g, "/").replace(/\/+$/, "") || "/";
  if (norm === "~") return "~";
  if (home) {
    const homeNorm = home.replace(/\\/g, "/").replace(/\/+$/, "");
    if (homeNorm && norm.toLowerCase() === homeNorm.toLowerCase()) return "~";
  }
  const parts = norm.split("/").filter(Boolean);
  return parts.pop() ?? norm;
}

/**
 * Shell label for pane titles. WSL panes use the distro name (e.g. "Ubuntu"),
 * not "wsl" / "bash".
 */
export function wslShellLabel(distroName: string): string {
  return distroName.replace(/\0/g, "").trim() || "WSL";
}

/** Auto-name panes: "<shell> · <cwd basename>". */
export function autoPaneTitle(shellName: string, cwd?: string, home?: string): string {
  const shell = shellName.trim() || "shell";
  if (!cwd) return shell;
  return `${shell} · ${cwdBasename(cwd, home)}`;
}

/**
 * Deduplicate against existing display names: "pwsh · RXTerm (2)".
 * Callers must pass titles from the whole window (all tabs), not a single tab.
 */
export function uniquifyPaneName(base: string, existing: Iterable<string>): string {
  const taken = new Set(existing);
  if (!taken.has(base)) return base;
  let n = 2;
  while (taken.has(`${base} (${n})`)) n += 1;
  return `${base} (${n})`;
}

function collectTitles(root: PaneNode, out: string[] = []): string[] {
  if (root.kind === "leaf") {
    out.push(root.session.title);
    return out;
  }
  for (const child of root.children) collectTitles(child, out);
  return out;
}

export function createLeaf(
  profileId: string,
  shellName: string,
  cwd?: string,
  sessionId = nextId("sess"),
  opts?: { home?: string; existingTitles?: Iterable<string> },
): LeafPane {
  const autoName = autoPaneTitle(shellName, cwd, opts?.home);
  const title = uniquifyPaneName(autoName, opts?.existingTitles ?? []);
  return {
    kind: "leaf",
    id: nextId("pane"),
    session: {
      sessionId,
      profileId,
      shellName,
      cwd,
      autoName,
      title,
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

/**
 * Track cwd for M2 shell integration. M1 display names stay on the starting cwd
 * unless the user has not renamed and callers opt into refreshing the auto name.
 */
export function updateLeafCwd(
  root: PaneNode,
  leafId: PaneId,
  cwd: string,
  opts?: { refreshAutoName?: boolean; home?: string },
): PaneNode {
  const leaf = findLeaf(root, leafId);
  if (!leaf) return root;

  let session = { ...leaf.session, cwd };
  if (opts?.refreshAutoName && !session.customName) {
    const autoName = autoPaneTitle(session.shellName, cwd, opts.home);
    const others = collectTitles(root).filter((t) => t !== leaf.session.title);
    session = {
      ...session,
      autoName,
      title: uniquifyPaneName(autoName, others),
    };
  }

  return replaceNode(root, leafId, { ...leaf, session });
}

/** User rename sticks until cleared. */
export function renameLeaf(root: PaneNode, leafId: PaneId, customName: string): PaneNode {
  const leaf = findLeaf(root, leafId);
  if (!leaf) return root;
  const name = customName.trim();
  if (!name) return root;
  const next: LeafPane = {
    ...leaf,
    session: {
      ...leaf.session,
      customName: name,
      title: name,
    },
  };
  return replaceNode(root, leafId, next);
}

export function countLeaves(root: PaneNode): number {
  if (root.kind === "leaf") return 1;
  return root.children.reduce((n, c) => n + countLeaves(c), 0);
}

/**
 * Remove a leaf. Returns null if the tree would be empty.
 * A split with one remaining child is replaced by that child.
 */
export function removeLeaf(root: PaneNode, leafId: PaneId): PaneNode | null {
  if (root.kind === "leaf") {
    return root.id === leafId ? null : root;
  }

  const children: PaneNode[] = [];
  for (const child of root.children) {
    const next = removeLeaf(child, leafId);
    if (next) children.push(next);
  }

  if (children.length === 0) return null;
  if (children.length === 1) return children[0]!;
  const sizes = children.map(() => 1 / children.length);
  return { ...root, children, sizes };
}
