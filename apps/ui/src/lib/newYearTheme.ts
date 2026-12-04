/**
 * New Year seasonal tokens — the TypeScript mirror of `themes/new-year.json`.
 *
 * Only tokens live here. The egui desktop shell (Phase 8) compiles the same
 * JSON with `include_str!`, so this file and the JSON must stay identical;
 * `tools/perf/check-theme-contrast.py` fails on any drift.
 */

export type SeasonalTheme = "default" | "new_year";

export interface SeasonalPalette {
  background: string;
  backgroundDeep: string;
  surface: string;
  surfaceStrong: string;
  control: string;
  soft: string;
  border: string;
  text: string;
  textSecondary: string;
  accent: string;
  accentIce: string;
  green: string;
  amber: string;
  red: string;
  gradient: [string, string, string];
  garland: string;
  snow: string;
}

export const NEW_YEAR_DARK: SeasonalPalette = {
  background: "#0b0e0d",
  backgroundDeep: "#060807",
  surface: "#131816",
  surfaceStrong: "#1b221f",
  control: "#171d1b",
  soft: "#202925",
  border: "#2f3c36",
  text: "#f8f5ee",
  textSecondary: "#bcc4be",
  accent: "#f2c96b",
  accentIce: "#ff7a80",
  green: "#5ee09b",
  amber: "#f2c96b",
  red: "#ff7a80",
  gradient: ["#0b0e0d", "#121a16", "#060807"],
  garland: "#f2c96b",
  snow: "#f8f5ee",
};

export const NEW_YEAR_LIGHT: SeasonalPalette = {
  background: "#f9f6f0",
  backgroundDeep: "#efeae0",
  surface: "#ffffff",
  surfaceStrong: "#f5f0e6",
  control: "#f2ece0",
  soft: "#e9e2d4",
  border: "#d6ccbc",
  text: "#1a1714",
  textSecondary: "#574f46",
  accent: "#b0252c",
  accentIce: "#146642",
  green: "#146642",
  amber: "#855800",
  red: "#b0252c",
  gradient: ["#f9f6f0", "#f4efe5", "#eae2d3"],
  garland: "#b0252c",
  snow: "#f8f5ee",
};

export function seasonalPalette(dark: boolean): SeasonalPalette {
  return dark ? NEW_YEAR_DARK : NEW_YEAR_LIGHT;
}

export function normalizeSeasonalTheme(value: unknown): SeasonalTheme {
  return value === "new_year" ? "new_year" : "default";
}

/** Dec 1 through Jan 15 inclusive; mirrors `isNewYearSeason` in Kotlin. */
export function newYearSeasonActive(date = new Date()): boolean {
  const month = date.getMonth() + 1;
  return month === 12 || (month === 1 && date.getDate() <= 15);
}

function rgba(hex: string, alpha: number): string {
  const raw = hex.replace("#", "");
  const r = Number.parseInt(raw.slice(0, 2), 16);
  const g = Number.parseInt(raw.slice(2, 4), 16);
  const b = Number.parseInt(raw.slice(4, 6), 16);
  return `rgba(${r}, ${g}, ${b}, ${alpha})`;
}

const SEASON_VARIABLES = [
  "--color-bg",
  "--color-surface",
  "--color-card",
  "--color-text",
  "--color-text-dim",
  "--color-text-faint",
  "--color-border",
  "--color-border-strong",
  "--color-settings-divider",
  "--color-glass-bg",
  "--color-glass-bg-strong",
  "--color-bg-aura-1",
  "--color-bg-aura-2",
  "--color-bg-aura-3",
  "--season-accent",
  "--season-accent-ice",
  "--season-garland",
  "--season-snow",
] as const;

/**
 * Applies the seasonal background/surface/text roles. The accent stays the
 * user's or provider's when they chose one; otherwise the caller passes the
 * seasonal gold.
 */
export function applyNewYearPalette(
  root: HTMLElement,
  palette: SeasonalPalette,
  accent: string,
  isLight: boolean,
): void {
  // `body` sets its own --color-bg for the signal layout, so the seasonal
  // values must land on both the root and the body to win over that rule.
  const targets = typeof document !== "undefined" && document.body !== root
    ? [root, document.body]
    : [root];
  const paint = (element: HTMLElement) => {
    element.style.setProperty("--color-bg", palette.background);
    element.style.setProperty("--color-surface", palette.surface);
    element.style.setProperty("--color-card", palette.surfaceStrong);
    element.style.setProperty("--color-text", palette.text);
    element.style.setProperty("--color-text-dim", rgba(palette.text, 0.68));
    element.style.setProperty("--color-text-faint", rgba(palette.text, 0.44));
    element.style.setProperty("--color-border", palette.border);
    element.style.setProperty("--color-border-strong", rgba(palette.text, 0.16));
    element.style.setProperty("--color-settings-divider", palette.border);
    element.style.setProperty("--color-glass-bg", rgba(palette.surface, 0.55));
    element.style.setProperty("--color-glass-bg-strong", rgba(palette.surfaceStrong, 0.78));
    element.style.setProperty("--color-bg-aura-1", rgba(palette.accentIce, isLight ? 0.12 : 0.16));
    element.style.setProperty("--color-bg-aura-2", rgba(palette.accent, isLight ? 0.10 : 0.08));
    element.style.setProperty("--color-bg-aura-3", rgba(palette.accentIce, isLight ? 0.08 : 0.08));
    element.style.setProperty("--season-accent", accent);
    element.style.setProperty("--season-accent-ice", palette.accentIce);
    element.style.setProperty("--season-garland", palette.garland);
    element.style.setProperty("--season-snow", palette.snow);
  };
  targets.forEach(paint);
  if (typeof document !== "undefined") {
    document.body.dataset.season = "new_year";
  }
}

/** Restores the base theme by dropping every seasonal override. */
export function clearNewYearPalette(root: HTMLElement): void {
  if (typeof document !== "undefined") {
    delete document.body.dataset.season;
  }
  const targets = typeof document !== "undefined" && document.body !== root
    ? [root, document.body]
    : [root];
  targets.forEach((element) => SEASON_VARIABLES.forEach((name) => element.style.removeProperty(name)));
}
