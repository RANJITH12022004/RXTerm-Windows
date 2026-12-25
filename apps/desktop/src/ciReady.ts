/**
 * After mount + first paint, tell the Rust shell the UI is up so CI smoke can
 * write RXTERM_CI_READY_FILE. Double rAF waits until after the browser paints.
 */
import { emit } from "@tauri-apps/api/event";

export const CI_FRONTEND_READY_EVENT = "ci-frontend-ready" as const;

/** Schedule the ready event once the next two animation frames have run. */
export function reportCiFrontendReadyAfterPaint(): () => void {
  let cancelled = false;
  let outer = 0;
  let inner = 0;

  outer = requestAnimationFrame(() => {
    inner = requestAnimationFrame(() => {
      if (cancelled) return;
      void emit(CI_FRONTEND_READY_EVENT).catch((err: unknown) => {
        // Outside Tauri (vitest / plain vite) emit fails; smoke only cares in-app.
        if (import.meta.env.DEV) {
          console.debug("ci-frontend-ready emit skipped:", err);
        }
      });
    });
  });

  return () => {
    cancelled = true;
    cancelAnimationFrame(outer);
    cancelAnimationFrame(inner);
  };
}
