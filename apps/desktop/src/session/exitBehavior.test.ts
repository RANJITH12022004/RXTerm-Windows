import { describe, expect, it } from "vitest";
import {
  DEFAULT_EXIT_BEHAVIOR,
  exitDisposition,
  formatExitBanner,
  formatExitHint,
  formatExitStatusLine,
  parseExitBehavior,
  shouldAutoClosePane,
} from "./exitBehavior";

describe("exit behavior", () => {
  it("defaults to keepOpen", () => {
    expect(DEFAULT_EXIT_BEHAVIOR).toBe("keepOpen");
    expect(parseExitBehavior(undefined)).toBe("keepOpen");
    expect(shouldAutoClosePane({ exitCode: 0 })).toBe(false);
    expect(exitDisposition({ exitCode: 0 })).toBe("keep");
  });

  it("closeOnSuccess closes only on exit code 0", () => {
    expect(shouldAutoClosePane({ exitCode: 0, exitBehavior: "closeOnSuccess" })).toBe(true);
    expect(shouldAutoClosePane({ exitCode: 1, exitBehavior: "closeOnSuccess" })).toBe(false);
    expect(shouldAutoClosePane({ exitCode: 3, exitBehavior: "closeOnSuccess" })).toBe(false);
  });

  it("close always auto-closes", () => {
    expect(shouldAutoClosePane({ exitCode: 0, exitBehavior: "close" })).toBe(true);
    expect(shouldAutoClosePane({ exitCode: 7, exitBehavior: "close" })).toBe(true);
  });

  it("formats status + restart/close hint", () => {
    expect(formatExitStatusLine(3)).toBe("[process exited with code 3]");
    expect(formatExitHint("windows")).toBe("Enter to restart, Ctrl+Shift+W to close");
    expect(formatExitHint("macos")).toBe("Enter to restart, Cmd+W to close");
    expect(formatExitBanner(0, "linux")).toContain("[process exited with code 0]");
    expect(formatExitBanner(0, "linux")).toContain("Ctrl+Shift+W");
  });
});
