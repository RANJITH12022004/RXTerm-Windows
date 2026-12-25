/**
 * xterm.js renderer selection: WebGL first, DOM on context loss or no WebGL2.
 * Canvas addon is not used (deprecated; removed in xterm 6).
 */
import type { Terminal } from "@xterm/xterm";
import { WebglAddon } from "@xterm/addon-webgl";

export type RendererKind = "webgl" | "dom";
export type RendererPreference = "auto" | RendererKind;

export interface RendererHandle {
  kind: RendererKind;
  dispose: () => void;
}

const MAX_WEBGL_RETRIES = 3;

/**
 * Attach the preferred renderer. Context loss on WebGL switches to DOM
 * (with limited WebGL retries for transient losses).
 */
export async function attachRenderer(
  term: Terminal,
  preference: RendererPreference = "auto",
): Promise<RendererHandle> {
  const order: RendererKind[] =
    preference === "auto" ? ["webgl", "dom"] : [preference];

  let lastError: unknown;
  for (const kind of order) {
    try {
      return await loadKind(term, kind);
    } catch (err) {
      lastError = err;
    }
  }
  throw lastError ?? new Error("no renderer available");
}

async function loadKind(term: Terminal, kind: RendererKind): Promise<RendererHandle> {
  if (kind === "dom") {
    return { kind: "dom", dispose: () => undefined };
  }

  const addon = new WebglAddon();
  let retries = 0;
  let disposed = false;
  const active: RendererHandle = {
    kind: "webgl",
    dispose: () => {
      disposed = true;
      addon.dispose();
    },
  };

  const fallToDom = () => {
    active.kind = "dom";
    active.dispose = () => undefined;
  };

  addon.onContextLoss(() => {
    if (disposed) return;
    try {
      addon.dispose();
    } catch {
      // ignore
    }
    fallToDom();

    if (retries < MAX_WEBGL_RETRIES) {
      retries += 1;
      window.setTimeout(() => {
        if (disposed) return;
        try {
          const again = new WebglAddon();
          term.loadAddon(again);
          active.kind = "webgl";
          active.dispose = () => {
            disposed = true;
            again.dispose();
          };
          again.onContextLoss(() => {
            try {
              again.dispose();
            } catch {
              // ignore
            }
            fallToDom();
          });
        } catch {
          fallToDom();
        }
      }, 5000);
    }
  });

  term.loadAddon(addon);
  return active;
}
