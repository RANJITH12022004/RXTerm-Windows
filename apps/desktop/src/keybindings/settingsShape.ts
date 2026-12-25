/**
 * T23 / settings.keybindings shape (Windows Terminal style).
 *
 * Stored in settings.json as an **array** of entries so QA remap tests can
 * append/override by `{ keys, command, args? }` without a nested map.
 * See `spec/settings-1.schema.json` and docs/TEST-HOOKS.md.
 */

/** One remappable binding, WT-style. */
export interface KeybindingEntry {
  /**
   * Chord string(s), e.g. `"ctrl+shift+t"`, `"ctrl+alt+left"`.
   * May be a single string or an array of alternatives.
   */
  keys: string | string[];
  /** Command / action id (matches KeyAction or a future command palette id). */
  command: string;
  /** Optional command args (profile id, tab index, …). */
  args?: Record<string, unknown>;
}

/** settings.keybindings value: ordered list of overrides (later wins on conflict). */
export type KeybindingsSetting = KeybindingEntry[];

export function isKeybindingEntry(value: unknown): value is KeybindingEntry {
  if (!value || typeof value !== "object") return false;
  const v = value as Record<string, unknown>;
  const keysOk =
    typeof v.keys === "string" ||
    (Array.isArray(v.keys) && v.keys.every((k) => typeof k === "string"));
  return keysOk && typeof v.command === "string";
}

export function parseKeybindingsSetting(value: unknown): KeybindingsSetting {
  if (!Array.isArray(value)) return [];
  return value.filter(isKeybindingEntry);
}
