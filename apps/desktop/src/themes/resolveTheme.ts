/**
 * Appearance theme modes: dark, light, follow-OS (system). Default is system.
 */

export type ThemeMode = "dark" | "light" | "system";
export type ResolvedScheme = "dark" | "light";

export const DEFAULT_THEME_MODE: ThemeMode = "system";

export interface ThemeTokens {
  scheme: ResolvedScheme;
  paletteId: "rx-dark" | "rx-light";
  ui: {
    bgDeep: string;
    bgPanel: string;
    border: string;
    text: string;
    textDim: string;
    accent: string;
    danger: string;
  };
}

const DARK: ThemeTokens = {
  scheme: "dark",
  paletteId: "rx-dark",
  ui: {
    bgDeep: "#0b0f14",
    bgPanel: "#121821",
    border: "#243041",
    text: "#e6edf5",
    textDim: "#8b9bb0",
    accent: "#3dd6c6",
    danger: "#ff4c60",
  },
};

const LIGHT: ThemeTokens = {
  scheme: "light",
  paletteId: "rx-light",
  ui: {
    bgDeep: "#f4f7fb",
    bgPanel: "#ffffff",
    border: "#d0d7de",
    text: "#0b0f14",
    textDim: "#57606a",
    accent: "#0d9488",
    danger: "#cf222e",
  },
};

/** Parse settings appearance.theme into a mode. Unknown values fall back to system. */
export function parseThemeMode(value: unknown): ThemeMode {
  if (value === "dark" || value === "light" || value === "system") return value;
  // Allow palette ids as explicit dark/light aliases.
  if (value === "rx-dark") return "dark";
  if (value === "rx-light") return "light";
  return DEFAULT_THEME_MODE;
}

export function resolveScheme(
  mode: ThemeMode,
  prefersDark: boolean,
): ResolvedScheme {
  if (mode === "dark") return "dark";
  if (mode === "light") return "light";
  return prefersDark ? "dark" : "light";
}

export function tokensForScheme(scheme: ResolvedScheme): ThemeTokens {
  return scheme === "dark" ? DARK : LIGHT;
}

export function resolveTheme(
  mode: ThemeMode = DEFAULT_THEME_MODE,
  prefersDark = true,
): ThemeTokens {
  return tokensForScheme(resolveScheme(mode, prefersDark));
}

/** Apply resolved UI tokens to a documentElement (CSS variables + color-scheme). */
export function applyThemeToDocument(
  tokens: ThemeTokens,
  root: HTMLElement = document.documentElement,
): void {
  root.dataset.theme = tokens.scheme;
  root.style.colorScheme = tokens.scheme;
  root.style.setProperty("--bg-0", tokens.ui.bgDeep);
  root.style.setProperty("--bg-1", tokens.ui.bgPanel);
  root.style.setProperty("--border", tokens.ui.border);
  root.style.setProperty("--fg", tokens.ui.text);
  root.style.setProperty("--muted", tokens.ui.textDim);
  root.style.setProperty("--accent", tokens.ui.accent);
  root.style.setProperty("--danger", tokens.ui.danger);
}
