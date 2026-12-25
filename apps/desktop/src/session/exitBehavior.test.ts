import { describe, expect, it } from "vitest";
import {
  exitDisposition,
  formatExitBanner,
  formatExitHint,
  formatExitStatusLine,
  shouldAutoClosePane,
} from "./exitBehavior";

describe("exit behavior", () => {
  it("keeps the pane by default even on exit 0", () => {
    expect(shouldAutoClosePane({ exitCode: 0 })).toBe(false);
    expect(shouldAutoClosePane({ exitCode: 0, closeOnExit: false })).toBe(false);
    expect(exitDisposition({ exitCode: 0 })).toBe("keep");
  });

  it("auto-closes only when exit code is 0 and closeOnExit is on", () => {
    expect(shouldAutoClosePane({ exitCode: 0, closeOnExit: true })).toBe(true);
    expect(shouldAutoClosePane({ exitCode: 1, closeOnExit: true })).toBe(false);
    expect(shouldAutoClosePane({ exitCode: 3, closeOnExit: true })).toBe(false);
    expect(exitDisposition({ exitCode: 0, closeOnExit: true })).toBe("auto-close");
  });

  it("formats status + restart/close hint", () => {
    expect(formatExitStatusLine(3)).toBe("[process exited with code 3]");
    expect(formatExitHint("windows")).toBe("Enter to restart, Ctrl+Shift+W to close");
    expect(formatExitHint("macos")).toBe("Enter to restart, Cmd+W to close");
    expect(formatExitBanner(0, "linux")).toContain("[process exited with code 0]");
    expect(formatExitBanner(0, "linux")).toContain("Ctrl+Shift+W");
  });
});
