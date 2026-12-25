/**
 * Default keybindings (M1 / Windows Terminal style).
 * macOS: Cmd replaces Ctrl+Shift for common app shortcuts; plain Ctrl reaches the shell.
 * Explicit Ctrl+… app chords (e.g. resize) still match when the chord declares ctrl.
 */

export type KeyAction =
  | "newTab"
  | "closePane"
  | "nextTab"
  | "prevTab"
  | "splitRight"
  | "splitDown"
  | "focusLeft"
  | "focusRight"
  | "focusUp"
  | "focusDown"
  | "resizeLeft"
  | "resizeRight"
  | "resizeUp"
  | "resizeDown"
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

const focusArrows: Record<"focusLeft" | "focusRight" | "focusUp" | "focusDown", KeyChord[]> = {
  focusLeft: [{ code: "ArrowLeft", alt: true }],
  focusRight: [{ code: "ArrowRight", alt: true }],
  focusUp: [{ code: "ArrowUp", alt: true }],
  focusDown: [{ code: "ArrowDown", alt: true }],
};

const resizeArrows: Record<
  "resizeLeft" | "resizeRight" | "resizeUp" | "resizeDown",
  KeyChord[]
> = {
  resizeLeft: [{ code: "ArrowLeft", ctrl: true, shift: true, alt: true }],
  resizeRight: [{ code: "ArrowRight", ctrl: true, shift: true, alt: true }],
  resizeUp: [{ code: "ArrowUp", ctrl: true, shift: true, alt: true }],
  resizeDown: [{ code: "ArrowDown", ctrl: true, shift: true, alt: true }],
};

/** Default chords per platform. */
export function defaultBindings(platform: PlatformKind): Record<KeyAction, KeyChord[]> {
  if (platform === "macos") {
    return {
      newTab: [{ code: "KeyT", meta: true }],
      closePane: [{ code: "KeyW", meta: true }],
      nextTab: [{ code: "BracketRight", meta: true, shift: true }],
      prevTab: [{ code: "BracketLeft", meta: true, shift: true }],
      splitRight: [{ code: "KeyD", meta: true }],
      splitDown: [{ code: "KeyD", meta: true, shift: true }],
      ...focusArrows,
      ...resizeArrows,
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

  // Windows / Linux: Alt+Shift splits; Ctrl+Shift for most app actions.
  // Plain Ctrl+W/T reach the shell. V1 split aliases kept as extras.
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
    ...focusArrows,
    ...resizeArrows,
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
    if (chord.ctrl) {
      // Explicit Ctrl in the chord (resize) — match declared modifiers.
      if (!event.ctrlKey) return false;
      if (!!chord.meta !== event.metaKey) return false;
    } else {
      // App chords use Meta; any Ctrl keypress passes through to the shell.
      if (event.ctrlKey) return false;
      if (!!chord.meta !== event.metaKey) return false;
    }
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
