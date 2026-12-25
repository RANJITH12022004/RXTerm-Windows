/**
 * Create an xterm.js Terminal with M1 addons:
 * webgl (DOM fallback on context loss / no WebGL2), fit, search, web-links,
 * unicode11, clipboard. No canvas addon.
 */
import { Terminal } from "@xterm/xterm";
import { FitAddon } from "@xterm/addon-fit";
import { SearchAddon } from "@xterm/addon-search";
import { WebLinksAddon } from "@xterm/addon-web-links";
import { Unicode11Addon } from "@xterm/addon-unicode11";
import { ClipboardAddon } from "@xterm/addon-clipboard";
import { attachRenderer, type RendererHandle, type RendererPreference } from "./renderer";

export interface CreatedTerminal {
  terminal: Terminal;
  fit: FitAddon;
  search: SearchAddon;
  renderer: RendererHandle;
}

export async function createTerminal(options?: {
  scrollback?: number;
  renderer?: RendererPreference;
  windowsPty?: { backend: "conpty"; buildNumber: number };
}): Promise<CreatedTerminal> {
  const terminal = new Terminal({
    scrollback: options?.scrollback ?? 10_000,
    allowProposedApi: true,
    rightClickSelectsWord: false,
    windowsPty: options?.windowsPty,
  });

  const fit = new FitAddon();
  const search = new SearchAddon();
  const links = new WebLinksAddon();
  const unicode11 = new Unicode11Addon();
  const clipboard = new ClipboardAddon();

  terminal.loadAddon(fit);
  terminal.loadAddon(search);
  terminal.loadAddon(links);
  terminal.loadAddon(unicode11);
  terminal.loadAddon(clipboard);
  terminal.unicode.activeVersion = "11";

  const renderer = await attachRenderer(terminal, options?.renderer ?? "auto");

  return { terminal, fit, search, renderer };
}
