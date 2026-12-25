/**
 * Shell-exit UI policy (M1):
 * terminal.exitBehavior = "keepOpen" (default) | "closeOnSuccess" | "close"
 */

import type { PlatformKind } from "../keybindings/defaults";

export type ExitBehavior = "keepOpen" | "closeOnSuccess" | "close";

export const DEFAULT_EXIT_BEHAVIOR: ExitBehavior = "keepOpen";

export interface ExitPolicyInput {
  exitCode: number;
  /** Setting terminal.exitBehavior; default keepOpen. */
  exitBehavior?: ExitBehavior;
}

export type ExitDisposition = "auto-close" | "keep";

export function parseExitBehavior(value: unknown): ExitBehavior {
  if (value === "keepOpen" || value === "closeOnSuccess" || value === "close") {
    return value;
  }
  // Legacy aliases from earlier wording.
  if (value === true || value === "closeOnExit") return "closeOnSuccess";
  if (value === false) return "keepOpen";
  return DEFAULT_EXIT_BEHAVIOR;
}

export function shouldAutoClosePane(input: ExitPolicyInput): boolean {
  const behavior = input.exitBehavior ?? DEFAULT_EXIT_BEHAVIOR;
  if (behavior === "close") return true;
  if (behavior === "closeOnSuccess") return input.exitCode === 0;
  return false;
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
