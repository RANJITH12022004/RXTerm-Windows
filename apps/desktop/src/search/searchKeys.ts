/**
 * Search bar keys (M1 PM decision):
 * Enter = next, Shift+Enter = previous, Esc = close.
 * F3 / Shift+F3 are aliases.
 */

export type SearchBarAction = "next" | "prev" | "close";

export function matchSearchBarKey(
  event: Pick<KeyboardEvent, "code" | "key" | "shiftKey" | "ctrlKey" | "altKey" | "metaKey">,
): SearchBarAction | null {
  // Esc closes regardless of other modifiers that might linger.
  if (event.code === "Escape" || event.key === "Escape") {
    return "close";
  }

  // Do not steal Ctrl/Cmd chords while the search input is focused.
  if (event.ctrlKey || event.altKey || event.metaKey) {
    return null;
  }

  if (event.code === "Enter" || event.key === "Enter") {
    return event.shiftKey ? "prev" : "next";
  }

  if (event.code === "F3") {
    return event.shiftKey ? "prev" : "next";
  }

  return null;
}
