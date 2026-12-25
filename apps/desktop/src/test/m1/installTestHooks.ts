/**
 * Install window.__RXTERM_TEST__ only in DEV or MODE === "test".
 * Release / production builds must never call this (CI asserts absence).
 */
import { detectPlatform } from "../../keybindings/defaults";
import { DEFAULT_EXIT_BEHAVIOR } from "../../session/exitBehavior";
import { DEFAULT_THEME_MODE, resolveTheme } from "../../themes/resolveTheme";
import {
  RXTERM_TEST_HOOK_VERSION,
  type BufferSnapshot,
  type PaneNameInfo,
  type RecorderStateSnapshot,
  type RxtermTestApi,
  type SearchStateSnapshot,
  type WorkspaceSnapshot,
} from "./contract";

export function shouldExposeTestHooks(
  env: { DEV?: boolean; MODE?: string } = import.meta.env,
): boolean {
  return Boolean(env.DEV) || env.MODE === "test";
}

const emptyBuffer = (): BufferSnapshot => ({
  cols: 80,
  rows: 24,
  lines: [],
  scrollback: 0,
  cursor: { x: 0, y: 0 },
  altScreen: false,
  bracketedPaste: false,
  viewportY: 0,
  baseY: 0,
});

const emptyWorkspace = (): WorkspaceSnapshot => ({
  tabs: [],
  activeTabId: "",
  activePaneId: null,
  zoomedPaneId: null,
});

/**
 * Stub API until T05/T07/T15 wire real pane/session state.
 * UI tasks replace methods by mutating the installed object or reinstalling.
 */
export function createStubTestApi(): RxtermTestApi {
  return {
    version: RXTERM_TEST_HOOK_VERSION,
    getOs: () => detectPlatform(),
    listPanes: () => [],
    getActivePaneId: () => null,
    getBufferText: () => "",
    getBuffer: () => emptyBuffer(),
    getSelectionText: () => "",
    getTerminalSize: () => ({ cols: 80, rows: 24 }),
    getActiveRenderer: () => "dom",
    getLoadedAddons: () => ["fit", "search", "web-links", "unicode11", "clipboard"],
    simulateWebglContextLoss: () => undefined,
    getPaneTree: () => emptyWorkspace(),
    getPaneNames: (): PaneNameInfo[] => [],
    getRecorderState: (): RecorderStateSnapshot => ({
      available: false,
      flightRecorder: "off",
      manualRecording: false,
    }),
    getSearchState: (): SearchStateSnapshot => ({
      open: false,
      query: "",
      resultIndex: 0,
      resultCount: 0,
      caseSensitive: false,
      wholeWord: false,
      regex: false,
    }),
    getSettings: () => ({
      appearance: { theme: DEFAULT_THEME_MODE },
      terminal: { exitBehavior: DEFAULT_EXIT_BEHAVIOR },
    }),
    getThemeId: () => resolveTheme(DEFAULT_THEME_MODE, true).paletteId,
    getIpcLog: () => [],
    flush: async () => undefined,
  };
}

export function installTestHooks(api: RxtermTestApi = createStubTestApi()): boolean {
  if (typeof window === "undefined") return false;
  if (!shouldExposeTestHooks()) {
    delete window.__RXTERM_TEST__;
    return false;
  }
  window.__RXTERM_TEST__ = api;
  return true;
}

export function uninstallTestHooks(): void {
  if (typeof window !== "undefined") {
    delete window.__RXTERM_TEST__;
  }
}
