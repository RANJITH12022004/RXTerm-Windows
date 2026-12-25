/**
 * Default keybindings (M1 / Windows Terminal style).
 * macOS: Cmd replaces Ctrl+Shift for app shortcuts; Ctrl always reaches the shell.
 */

export type KeyAction =
  | "newTab"
  | "closePane"
  | "nextTab"
  | "prevTab"
  | "splitRight"
  | "splitDown"
  | "copy"
  | "paste"
  | "search"
  | "commandPalette"
  | "settings"
  | "fontZoomIn"
  | "fontZoomOut"
  | "fontZoomReset";

export interface KeyChord {
  /** KeyboardEvent.code */
  code: string;
  ctrl?: boolean;
  shift?: boolean;
  alt?: boolean;
  meta?: boolean;
}

export type PlatformKind = "windows" | "linux" | "macos";

export function detectPlatform(
  platform = typeof navigator !== "undefined" ? navigator.platform : "",
  userAgent = typeof navigator !== "undefined" ? navigator.userAgent : "",
): PlatformKind {
  if (/Mac|iPhone|iPad|iPod/i.test(platform) || /Mac OS X/i.test(userAgent)) {
    return "macos";
  }
  if (/Win/i.test(platform) || /Windows/i.test(userAgent)) {
    return "windows";
  }
  return "linux";
}

/** Default chords per platform. Plain Ctrl (no Cmd) is never bound on macOS. */
export function defaultBindings(platform: PlatformKind): Record<KeyAction, KeyChord[]> {
  if (platform === "macos") {
    return {
      newTab: [{ code: "KeyT", meta: true }],
      closePane: [{ code: "KeyW", meta: true }],
      nextTab: [{ code: "BracketRight", meta: true, shift: true }],
      prevTab: [{ code: "BracketLeft", meta: true, shift: true }],
      splitRight: [{ code: "KeyD", meta: true }],
      splitDown: [{ code: "KeyD", meta: true, shift: true }],
      copy: [{ code: "KeyC", meta: true }],
      paste: [{ code: "KeyV", meta: true }],
      search: [{ code: "KeyF", meta: true }],
      commandPalette: [{ code: "KeyP", meta: true, shift: true }],
      settings: [{ code: "Comma", meta: true }],
      fontZoomIn: [{ code: "Equal", meta: true }],
      fontZoomOut: [{ code: "Minus", meta: true }],
      fontZoomReset: [{ code: "Digit0", meta: true }],
    };
  }

  // Windows / Linux: Ctrl+Shift for app actions. Plain Ctrl+W/T reach the shell.
  return {
    newTab: [{ code: "KeyT", ctrl: true, shift: true }],
    closePane: [{ code: "KeyW", ctrl: true, shift: true }],
    nextTab: [{ code: "Tab", ctrl: true }],
    prevTab: [{ code: "Tab", ctrl: true, shift: true }],
    splitRight: [
      { code: "Equal", alt: true, shift: true },
      { code: "KeyE", ctrl: true, shift: true },
    ],
    splitDown: [
      { code: "Minus", alt: true, shift: true },
      { code: "KeyD", ctrl: true, shift: true },
    ],
    copy: [{ code: "KeyC", ctrl: true, shift: true }],
    paste: [{ code: "KeyV", ctrl: true, shift: true }],
    search: [{ code: "KeyF", ctrl: true, shift: true }],
    commandPalette: [{ code: "KeyP", ctrl: true, shift: true }],
    settings: [{ code: "Comma", ctrl: true }],
    fontZoomIn: [{ code: "Equal", ctrl: true }],
    fontZoomOut: [{ code: "Minus", ctrl: true }],
    fontZoomReset: [{ code: "Digit0", ctrl: true }],
  };
}

export function chordMatches(
  event: Pick<KeyboardEvent, "code" | "ctrlKey" | "shiftKey" | "altKey" | "metaKey">,
  chord: KeyChord,
  platform: PlatformKind,
): boolean {
  if (event.code !== chord.code) return false;
  if (!!chord.shift !== event.shiftKey) return false;
  if (!!chord.alt !== event.altKey) return false;
  if (platform === "macos") {
    // Ctrl always passes through to the shell — app chords use Meta only.
    if (event.ctrlKey) return false;
    if (!!chord.meta !== event.metaKey) return false;
    if (!!chord.ctrl) return false;
  } else {
    if (!!chord.ctrl !== event.ctrlKey) return false;
    if (!!chord.meta !== event.metaKey) return false;
  }
  return true;
}

export function matchAction(
  event: Pick<KeyboardEvent, "code" | "ctrlKey" | "shiftKey" | "altKey" | "metaKey">,
  platform: PlatformKind,
  bindings = defaultBindings(platform),
): KeyAction | null {
  for (const [action, chords] of Object.entries(bindings) as [KeyAction, KeyChord[]][]) {
    if (chords.some((c) => chordMatches(event, c, platform))) {
      return action;
    }
  }
  return null;
}
