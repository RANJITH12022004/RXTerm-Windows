/**
 * RXTerm V2 M1 test-hook contract (Frontxie / front-end QA).
 * Implemented by window.__RXTERM_TEST__ in dev/test builds only.
 */

export const RXTERM_TEST_HOOK_VERSION = 1 as const;

export type TestOs = "windows" | "linux" | "macos";
/** Active xterm renderer — canvas addon is not used (WebGL → DOM only). */
export type TestRenderer = "webgl" | "dom";
export type TestAddon =
  | "webgl"
  | "fit"
  | "search"
  | "web-links"
  | "unicode11"
  | "clipboard";

export interface BufferSnapshot {
  cols: number;
  rows: number;
  lines: string[];
  scrollback: number;
  cursor: { x: number; y: number };
  altScreen: boolean;
  bracketedPaste: boolean;
  viewportY: number;
  baseY: number;
}

export type PaneNodeSnapshot =
  | {
      kind: "leaf";
      paneId: string;
      sessionId: string;
      shell: string;
      cwd: string | null;
      name: string;
      autoName: string;
      customName?: string;
      focused: boolean;
      state: string;
      exitCode?: number;
    }
  | {
      kind: "split";
      paneId: string;
      direction: "row" | "column";
      children: PaneNodeSnapshot[];
      sizes: number[];
    };

export interface TabSnapshot {
  tabId: string;
  title: string;
  customTitle?: string;
  active: boolean;
  activePaneId: string;
  zoomedPaneId?: string;
  root: PaneNodeSnapshot;
}

export interface WorkspaceSnapshot {
  tabs: TabSnapshot[];
  activeTabId: string;
  activePaneId: string | null;
  zoomedPaneId?: string | null;
}

export interface PaneNameInfo {
  paneId: string;
  tabId: string;
  name: string;
  autoName: string;
  shell: string;
  cwd: string | null;
  renamed: boolean;
}

export interface SearchStateSnapshot {
  open: boolean;
  query: string;
  resultIndex: number;
  resultCount: number;
  caseSensitive: boolean;
  wholeWord: boolean;
  regex: boolean;
}

export interface RecorderStateSnapshot {
  available: boolean;
  flightRecorder: "off" | "on";
  manualRecording: boolean;
}

export interface IpcLogEntry {
  cmd: string;
  args: unknown;
  at: number;
}

export interface GetBufferTextOptions {
  includeScrollback?: boolean;
}

/** Read-only test API on window.__RXTERM_TEST__ (dev/test builds only). */
export interface RxtermTestApi {
  version: typeof RXTERM_TEST_HOOK_VERSION;
  getOs(): TestOs;
  listPanes(): string[];
  getActivePaneId(): string | null;
  getBufferText(paneId?: string, opts?: GetBufferTextOptions): string;
  getBuffer(paneId?: string): BufferSnapshot;
  getSelectionText(paneId?: string): string;
  getTerminalSize(paneId?: string): { cols: number; rows: number };
  getActiveRenderer(paneId?: string): TestRenderer;
  getLoadedAddons(paneId?: string): TestAddon[];
  /** Test builds only — triggers WEBGL_lose_context on the pane canvas. */
  simulateWebglContextLoss(paneId?: string): void;
  getPaneTree(): WorkspaceSnapshot;
  getPaneNames(): PaneNameInfo[];
  getRecorderState(): RecorderStateSnapshot;
  getSearchState(paneId?: string): SearchStateSnapshot;
  getSettings(): Record<string, unknown>;
  getThemeId(): string;
  getIpcLog(): IpcLogEntry[];
  flush(paneId?: string): Promise<void>;
}

declare global {
  interface Window {
    __RXTERM_TEST__?: RxtermTestApi;
  }
}

export {};
