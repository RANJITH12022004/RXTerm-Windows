import { afterEach, describe, expect, it } from "vitest";
import {
  createStubTestApi,
  installTestHooks,
  shouldExposeTestHooks,
  uninstallTestHooks,
} from "./installTestHooks";
import { RXTERM_TEST_HOOK_VERSION } from "./contract";
import { TESTIDS } from "./testids";

describe("test hooks gate", () => {
  afterEach(() => {
    uninstallTestHooks();
  });

  it("exposes hooks only in DEV or MODE=test", () => {
    expect(shouldExposeTestHooks({ DEV: true, MODE: "development" })).toBe(true);
    expect(shouldExposeTestHooks({ DEV: false, MODE: "test" })).toBe(true);
    expect(shouldExposeTestHooks({ DEV: false, MODE: "production" })).toBe(false);
  });

  it("installs a versioned stub API in vitest (MODE=test)", () => {
    expect(installTestHooks()).toBe(true);
    expect(window.__RXTERM_TEST__?.version).toBe(RXTERM_TEST_HOOK_VERSION);
    expect(window.__RXTERM_TEST__?.getRecorderState().available).toBe(false);
    expect(window.__RXTERM_TEST__?.getSettings().terminal).toMatchObject({
      exitBehavior: "keepOpen",
    });
    expect(createStubTestApi().getLoadedAddons()).not.toContain("canvas");
  });

  it("lists required data-testid tokens", () => {
    expect(TESTIDS.app).toBe("rx-app");
    expect(TESTIDS.paneExited).toBe("pane-exited");
    expect(TESTIDS.searchInput).toBe("search-input");
    expect(TESTIDS.rendererIndicator).toBe("renderer-indicator");
  });
});
