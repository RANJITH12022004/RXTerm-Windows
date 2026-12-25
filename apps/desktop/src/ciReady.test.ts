import { afterEach, describe, expect, it, vi } from "vitest";

const emit = vi.fn(async (_event: string) => undefined);

vi.mock("@tauri-apps/api/event", () => ({
  emit: (event: string) => emit(event),
}));

describe("reportCiFrontendReadyAfterPaint", () => {
  afterEach(() => {
    emit.mockClear();
    vi.unstubAllGlobals();
  });

  it("emits ci-frontend-ready after two animation frames", async () => {
    const frames: FrameRequestCallback[] = [];
    vi.stubGlobal("requestAnimationFrame", (cb: FrameRequestCallback) => {
      frames.push(cb);
      return frames.length;
    });
    vi.stubGlobal("cancelAnimationFrame", vi.fn());

    const { reportCiFrontendReadyAfterPaint, CI_FRONTEND_READY_EVENT } =
      await import("./ciReady");

    const cancel = reportCiFrontendReadyAfterPaint();
    expect(emit).not.toHaveBeenCalled();
    expect(frames).toHaveLength(1);

    frames[0]!(0);
    expect(emit).not.toHaveBeenCalled();
    expect(frames).toHaveLength(2);

    frames[1]!(16);
    expect(emit).toHaveBeenCalledWith(CI_FRONTEND_READY_EVENT);

    cancel();
  });

  it("does not emit after cancel", async () => {
    const frames: FrameRequestCallback[] = [];
    vi.stubGlobal("requestAnimationFrame", (cb: FrameRequestCallback) => {
      frames.push(cb);
      return frames.length;
    });
    vi.stubGlobal("cancelAnimationFrame", vi.fn());

    const { reportCiFrontendReadyAfterPaint } = await import("./ciReady");
    const cancel = reportCiFrontendReadyAfterPaint();
    cancel();
    frames[0]?.(0);
    frames[1]?.(16);
    expect(emit).not.toHaveBeenCalled();
  });
});
