import {
  DEFAULT_ACCENT_COLOR,
  SIGNAL_ACCENT_COLOR,
  SIGNAL_ACCENT_LIGHT,
  DEFAULT_ACCENT_SOFT,
  DEFAULT_ACCENT_STRONG,
  type AppPreferences,
  type SubscriptionTheme,
} from "./api";
import { resolveLanguage } from "./i18n";
import { rememberBootAppearance } from "./bootAppearance";
import {
  applyNewYearPalette,
  clearNewYearPalette,
  normalizeSeasonalTheme,
  seasonalPalette,
} from "./newYearTheme";

interface VisualPreferenceOptions {
  includeUiScale?: boolean;
}

export function applyVisualPreferences(
  preferences: AppPreferences,
  providerTheme?: SubscriptionTheme | null,
  options: VisualPreferenceOptions = {},
) {
  if (typeof window === "undefined") return () => {};

  const includeUiScale = options.includeUiScale ?? true;
  const isHexColor = (value: string | null | undefined): value is string =>
    typeof value === "string" && /^#[0-9a-fA-F]{6}$/.test(value.trim());
  const providerAccent = providerTheme?.accent;
  const providerOrb1 = providerTheme?.orb1;
  const providerOrb2 = providerTheme?.orb2;
  const themeAccent = isHexColor(providerAccent) ? providerAccent.trim() : null;
  const themeOrb1 = isHexColor(providerOrb1) ? providerOrb1.trim() : null;
  const themeOrb2 = isHexColor(providerOrb2) ? providerOrb2.trim() : null;
  const themeBlur =
    providerTheme && typeof providerTheme.blur === "number" && Number.isFinite(providerTheme.blur)
      ? providerTheme.blur
      : null;
  // A provider may choose colors and branding, never an alternate app layout.
  const effectiveUiStyle = preferences.ui_style;

  const media = window.matchMedia("(prefers-color-scheme: light)");
  const apply = () => {
    const resolvedTheme = preferences.theme_mode === "system"
      ? (media.matches ? "light" : "dark")
      : preferences.theme_mode;
    const isLightTheme = resolvedTheme === "light";
    const isBlackTheme = resolvedTheme === "black";
    document.documentElement.lang = resolveLanguage(preferences.language);
    document.body.dataset.theme = resolvedTheme;
    document.body.dataset.uiStyle = effectiveUiStyle;
    // Заготовка для следующего запуска: до прихода настроек интерфейс рисуется
    // именно ею, иначе на мгновение показывается стиль по умолчанию.
    rememberBootAppearance({
      uiStyle: effectiveUiStyle,
      themeMode: preferences.theme_mode,
      theme: resolvedTheme,
      navMotion: preferences.nav_icon_motion ? "on" : "off",
      homeView: preferences.home_view,
    });
    // Признак вместо класса: CSS сам решает, что делать, а перерисовка
    // ограничивается одним атрибутом.
    document.body.dataset.navMotion = preferences.nav_icon_motion ? "on" : "off";

    // Signal нарисован под тёплый эмбер. Пока пользователь не выбрал свой
    // акцент, стиль показывает макетный цвет; любой выбранный цвет главнее.
    const untouchedAccent = preferences.accent_mode === "preset"
      && preferences.accent_color.toLowerCase() === DEFAULT_ACCENT_COLOR;
    // В светлой теме эмбер темнеет, иначе оранжевый на белом не держит контраст.
    const styleAccent = effectiveUiStyle === "signal" && untouchedAccent
      ? (isLightTheme ? SIGNAL_ACCENT_LIGHT : SIGNAL_ACCENT_COLOR)
      : null;
    // Seasonal packs own the canvas; an untouched accent becomes the pack's
    // gold, while a deliberate user/provider colour always wins.
    const seasons = normalizeSeasonalTheme(preferences.seasonal_theme) === "new_year";
    const seasonalTokens = seasons ? seasonalPalette(!isLightTheme) : null;
    const accent = themeAccent
      ?? (seasonalTokens && untouchedAccent
        ? seasonalTokens.accent
        : styleAccent
          ?? (preferences.accent_mode === "system"
            ? readSystemAccentColor()
            : preferences.accent_color));
    const usesDefaultAccent = accent.toLowerCase() === DEFAULT_ACCENT_COLOR;
    const bright = usesDefaultAccent
      ? (isLightTheme ? DEFAULT_ACCENT_STRONG : DEFAULT_ACCENT_SOFT)
      : mixHex(accent, isLightTheme ? "#ffffff" : isBlackTheme ? "#f2f1ff" : "#d9d2ff", isBlackTheme ? 0.26 : 0.32);
    const soft = usesDefaultAccent ? DEFAULT_ACCENT_SOFT : mixHex(accent, "#ffffff", 0.58);
    const glow = hexToRgba(accent, isLightTheme ? 0.22 : isBlackTheme ? 0.22 : 0.28);
    const activeBg = hexToRgba(accent, isLightTheme ? 0.12 : isBlackTheme ? 0.14 : 0.16);
    const panel = hexToRgba(accent, isLightTheme ? 0.08 : isBlackTheme ? 0.07 : 0.10);
    const bgAura1 = hexToRgba(themeOrb1 ?? accent, isLightTheme ? 0.15 : isBlackTheme ? 0.09 : 0.20);
    const bgAura2 = hexToRgba(themeOrb2 ?? bright, isLightTheme ? 0.10 : isBlackTheme ? 0.06 : 0.12);
    const bgAura3 = hexToRgba(soft, isLightTheme ? 0.09 : isBlackTheme ? 0.07 : 0.13);
    const root = document.documentElement;
    // Drop last run's seasonal overrides first; the normal token pass below
    // then starts from a known baseline.
    clearNewYearPalette(root);
    const panelBrightness = clampVisual(preferences.interface_panel_brightness, 100, 60, 140);
    const transparency = clampVisual(preferences.interface_transparency, 0, 0, 80);
    const blur = clampVisual(themeBlur ?? preferences.interface_blur, 25, 0, 48);
    const rounding = clampVisual(preferences.interface_rounding, 100, 50, 180) / 100;
    const brightnessDelta = panelBrightness - 100;
    const overlayStrength = Math.min(1, Math.abs(brightnessDelta) / 40) * (brightnessDelta > 0 ? 0.18 : 0.22);
    const panelOverlay = brightnessDelta === 0
      ? "rgba(255, 255, 255, 0)"
      : brightnessDelta > 0
        ? `rgba(255, 255, 255, ${overlayStrength.toFixed(3)})`
        : `rgba(0, 0, 0, ${overlayStrength.toFixed(3)})`;
    const scaledRadius = (base: number) => `${Math.max(2, Math.round(base * rounding))}px`;

    const liquidGlass = effectiveUiStyle === "nimbo";
    const dotted = effectiveUiStyle === "dotted";
    // Signal — приборная панель: почти непрозрачные поверхности и лёгкое
    // размытие только под навигацией, чтобы цифры и графики читались чётко.
    const signal = effectiveUiStyle === "signal";
    const panelAlpha = liquidGlass
      ? Math.max(24, 72 - Math.round(transparency * 0.6))
      : dotted
        ? Math.max(88, 100 - Math.round(transparency * 0.2))
        : signal
          ? Math.max(78, 100 - Math.round(transparency * 0.34))
          : 100 - transparency;
    const controlAlpha = liquidGlass
      ? Math.max(22, 60 - Math.round(transparency * 0.46))
      : dotted
        ? Math.max(84, 100 - Math.round(transparency * 0.22))
        : signal
          ? Math.max(70, 100 - Math.round(transparency * 0.42))
          : Math.max(20, 100 - Math.round(transparency * 0.84));
    const backdropFilter = liquidGlass
      ? `blur(${blur}px) saturate(185%) contrast(108%)`
      : dotted
        ? "none"
        : signal
          ? `blur(${Math.round(blur * 0.5)}px) saturate(112%)`
          : `blur(${blur}px) saturate(118%)`;
    const softBackdropFilter = liquidGlass
      ? `blur(${Math.round(blur * 0.68)}px) saturate(165%) contrast(105%)`
      : dotted
        ? "none"
        : signal
          ? `blur(${Math.round(blur * 0.36)}px) saturate(108%)`
          : `blur(${Math.round(blur * 0.65)}px) saturate(112%)`;

    root.style.setProperty("--ui-panel-alpha-percent", `${panelAlpha}%`);
    root.style.setProperty("--ui-control-alpha-percent", `${controlAlpha}%`);
    root.style.setProperty("--ui-panel-overlay", panelOverlay);
    root.style.setProperty("--ui-blur", `${blur}px`);
    root.style.setProperty("--ui-backdrop-filter", backdropFilter);
    root.style.setProperty("--ui-backdrop-filter-soft", softBackdropFilter);
    root.style.setProperty("--ui-radius-xs", scaledRadius(4));
    root.style.setProperty("--ui-radius-sm", scaledRadius(8));
    root.style.setProperty("--ui-radius-md", scaledRadius(10));
    root.style.setProperty("--ui-radius-lg", scaledRadius(14));
    root.style.setProperty("--ui-radius-xl", scaledRadius(16));
    root.style.setProperty("--ui-radius-2xl", scaledRadius(22));
    root.style.setProperty("--ui-radius-3xl", scaledRadius(30));
    root.style.setProperty("--radius-sm", scaledRadius(4));
    root.style.setProperty("--radius-md", scaledRadius(6));
    root.style.setProperty("--radius-lg", scaledRadius(8));
    root.style.setProperty("--radius-xl", scaledRadius(12));
    root.style.setProperty("--radius-2xl", scaledRadius(16));
    root.style.setProperty("--radius-3xl", scaledRadius(24));
    root.style.setProperty("--color-accent", accent);
    // The unified UI keeps its geometry; user/provider colours still apply.
    const rgb = accent.replace("#", "");
    const channels = [0, 2, 4].map(i => parseInt(rgb.slice(i, i + 2), 16) / 255);
    const linear = channels.map(c => c <= 0.04045 ? c / 12.92 : Math.pow((c + 0.055) / 1.055, 2.4));
    const luminance = linear[0] * 0.2126 + linear[1] * 0.7152 + linear[2] * 0.0722;
    document.body.style.setProperty("--universal-primary", accent);
    document.body.style.setProperty("--universal-on-primary", luminance > 0.179 ? "#121212" : "#ffffff");

    root.style.setProperty("--color-accent-deep", usesDefaultAccent ? DEFAULT_ACCENT_STRONG : accent);
    root.style.setProperty("--color-accent-bright", bright);
    root.style.setProperty("--color-accent-soft", soft);
    root.style.setProperty("--color-status-connected", bright);
    root.style.setProperty("--color-status-connecting", accent);
    root.style.setProperty("--color-glow-accent", glow);
    root.style.setProperty("--color-accent-active-bg", activeBg);
    root.style.setProperty("--color-accent-panel", panel);
    root.style.setProperty("--color-bg-aura-1", bgAura1);
    root.style.setProperty("--color-bg-aura-2", bgAura2);
    root.style.setProperty("--color-bg-aura-3", bgAura3);
    root.style.setProperty("--app-ui-scale", String(preferences.servers_ui_scale / 100));

    if (seasonalTokens) {
      applyNewYearPalette(root, seasonalTokens, accent, isLightTheme);
    }

    if (includeUiScale) {
      document.body.style.setProperty("zoom", String(preferences.servers_ui_scale / 100));
    } else {
      document.body.style.removeProperty("zoom");
    }
  };

  apply();
  if (preferences.theme_mode === "system") {
    media.addEventListener("change", apply);
    return () => media.removeEventListener("change", apply);
  }
  return () => {};
}

function clampVisual(value: unknown, fallback: number, min: number, max: number) {
  const numeric = typeof value === "number" ? value : Number(value);
  if (!Number.isFinite(numeric)) return fallback;
  return Math.min(max, Math.max(min, Math.round(numeric)));
}

function readSystemAccentColor(): string {
  const sample = document.createElement("span");
  sample.style.color = "Highlight";
  sample.style.position = "fixed";
  sample.style.visibility = "hidden";
  document.body.appendChild(sample);
  const value = getComputedStyle(sample).color;
  sample.remove();
  return cssColorToHex(value) ?? DEFAULT_ACCENT_COLOR;
}

function cssColorToHex(value: string): string | null {
  const match = value.match(/rgba?\((\d+),\s*(\d+),\s*(\d+)/i);
  if (!match) return null;
  return rgbToHex(Number(match[1]), Number(match[2]), Number(match[3]));
}

function mixHex(a: string, b: string, amount: number): string {
  const ca = hexToRgb(a);
  const cb = hexToRgb(b);
  if (!ca || !cb) return a;
  return rgbToHex(
    Math.round(ca.r + (cb.r - ca.r) * amount),
    Math.round(ca.g + (cb.g - ca.g) * amount),
    Math.round(ca.b + (cb.b - ca.b) * amount),
  );
}

function hexToRgba(hex: string, alpha: number): string {
  const rgb = hexToRgb(hex);
  if (!rgb) return `rgba(117, 167, 255, ${alpha})`;
  return `rgba(${rgb.r}, ${rgb.g}, ${rgb.b}, ${alpha})`;
}

function hexToRgb(hex: string): { r: number; g: number; b: number } | null {
  const match = hex.match(/^#?([0-9a-f]{6})$/i);
  if (!match) return null;
  const value = Number.parseInt(match[1], 16);
  return { r: (value >> 16) & 255, g: (value >> 8) & 255, b: value & 255 };
}

function rgbToHex(r: number, g: number, b: number): string {
  return `#${[r, g, b].map((x) => Math.max(0, Math.min(255, x)).toString(16).padStart(2, "0")).join("")}`;
}
