/**
 * Shell-exit UI policy (M1 PM decision):
 * keep the pane by default; auto-close only when exit_code === 0 AND closeOnExit.
 */

import type { PlatformKind } from "../keybindings/defaults";

export interface ExitPolicyInput {
  exitCode: number;
  /** Setting terminal.closeOnExit; default false. */
  closeOnExit?: boolean;
}

export type ExitDisposition = "auto-close" | "keep";

export function shouldAutoClosePane(input: ExitPolicyInput): boolean {
  const closeOnExit = input.closeOnExit === true;
  return closeOnExit && input.exitCode === 0;
}

export function exitDisposition(input: ExitPolicyInput): ExitDisposition {
  return shouldAutoClosePane(input) ? "auto-close" : "keep";
}

export function formatExitStatusLine(exitCode: number): string {
  return `[process exited with code ${exitCode}]`;
}

export function formatExitHint(platform: PlatformKind): string {
  const closeChord = platform === "macos" ? "Cmd+W" : "Ctrl+Shift+W";
  return `Enter to restart, ${closeChord} to close`;
}

export function formatExitBanner(exitCode: number, platform: PlatformKind): string {
  return `${formatExitStatusLine(exitCode)}\n${formatExitHint(platform)}`;
}

/** Mark a leaf session as exited (caller updates the split tree). */
export function markSessionExited<T extends { state: string; exitCode?: number }>(
  session: T,
  exitCode: number,
): T {
  return {
    ...session,
    state: "exited",
    exitCode,
  };
}
