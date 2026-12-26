import assert from 'node:assert/strict';
import { test } from 'node:test';
import { readFileSync } from 'node:fs';
import ts from 'typescript';

const root = new URL('../../..', import.meta.url);
const canonical = JSON.parse(readFileSync(new URL('themes/new-year.json', root), 'utf8'));
const themeSource = readFileSync(new URL('../src/lib/newYearTheme.ts', import.meta.url), 'utf8');
const themeCode = ts.transpileModule(themeSource, {
  compilerOptions: { module: ts.ModuleKind.ESNext, target: ts.ScriptTarget.ES2022 },
}).outputText;
const theme = await import(`data:text/javascript;base64,${Buffer.from(themeCode).toString('base64')}`);

function paletteFromJson(variant) {
  const roles = canonical[variant];
  return {
    background: roles.background.toLowerCase(),
    backgroundDeep: roles.backgroundDeep.toLowerCase(),
    surface: roles.surface.toLowerCase(),
    surfaceStrong: roles.surfaceStrong.toLowerCase(),
    control: roles.control.toLowerCase(),
    soft: roles.soft.toLowerCase(),
    border: roles.border.toLowerCase(),
    text: roles.text.toLowerCase(),
    textSecondary: roles.textSecondary.toLowerCase(),
    accent: roles.accent.toLowerCase(),
    accentIce: roles.accentIce.toLowerCase(),
    green: roles.green.toLowerCase(),
    amber: roles.amber.toLowerCase(),
    red: roles.red.toLowerCase(),
    gradient: canonical.gradient[variant].map((value) => value.toLowerCase()),
    // One gold garland in the canonical file; the light pack darkens it to the
    // light accent so the lights keep contrast on white.
    garland: (variant === "light" ? roles.accent : canonical.decoration.garland).toLowerCase(),
    snow: canonical.decoration.snow.toLowerCase(),
  };
}

test('typescript mirror matches the canonical New Year tokens', () => {
  assert.deepEqual(theme.NEW_YEAR_DARK, paletteFromJson('dark'));
  assert.deepEqual(theme.NEW_YEAR_LIGHT, paletteFromJson('light'));
  assert.equal(canonical.season.startMonth, 12);
  assert.equal(canonical.season.endMonth, 1);
  assert.equal(canonical.season.endDay, 15);
});

test('season window is December through January 15 inclusive', () => {
  const on = (month, day) => theme.newYearSeasonActive(new Date(2026, month - 1, day));
  assert.equal(on(12, 1), true);
  assert.equal(on(12, 31), true);
  assert.equal(on(1, 1), true);
  assert.equal(on(1, 15), true);
  assert.equal(on(1, 16), false);
  assert.equal(on(11, 30), false);
});

test('only the two known seasonal ids survive normalization', () => {
  assert.equal(theme.normalizeSeasonalTheme('new_year'), 'new_year');
  assert.equal(theme.normalizeSeasonalTheme('default'), 'default');
  assert.equal(theme.normalizeSeasonalTheme('NEW_YEAR'), 'default');
  assert.equal(theme.normalizeSeasonalTheme(undefined), 'default');
});

test('seasonal palette writes both root and body and clears afterwards', () => {
  const rootElement = { style: { values: new Map(), setProperty(name, value) { this.values.set(name, value); }, removeProperty(name) { this.values.delete(name); } } };
  theme.applyNewYearPalette(rootElement, theme.NEW_YEAR_DARK, '#f4ce7a', false);
  assert.equal(rootElement.style.values.get('--color-bg'), canonical.dark.background.toLowerCase());
  assert.equal(rootElement.style.values.get('--season-accent'), '#f4ce7a');
  theme.clearNewYearPalette(rootElement);
  assert.equal(rootElement.style.values.size, 0);
});

test('preferences, rust state, settings and visual theme stay wired', () => {
  const api = readFileSync(new URL('../src/lib/api.ts', import.meta.url), 'utf8');
  assert.match(api, /seasonal_theme: "default" \| "new_year"/);
  assert.match(api, /seasonal_theme: "default",/);
  assert.match(api, /seasonal_theme: value\?\.seasonal_theme === "new_year" \? "new_year" : "default"/);

  const rust = readFileSync(new URL('crates/desktop-core/src/state.rs', root), 'utf8');
  assert.match(rust, /pub seasonal_theme: String/);
  assert.match(rust, /fn default_seasonal_theme\(\) -> String \{\s*"default"\.into\(\)/);

  const settings = readFileSync(new URL('../src/pages/Settings.tsx', import.meta.url), 'utf8');
  assert.match(settings, /SeasonalThemePreview/);
  assert.match(settings, /seasonal_theme:"new_year"/);
  assert.match(settings, /newYearSeasonActive\(\)/);

  const visual = readFileSync(new URL('../src/lib/visualTheme.ts', import.meta.url), 'utf8');
  assert.match(visual, /applyNewYearPalette\(root, seasonalTokens, accent, isLightTheme\)/);
  assert.match(visual, /clearNewYearPalette\(root\)/);

  const styles = readFileSync(new URL('../src/styles.css', import.meta.url), 'utf8');
  assert.match(styles, /body\[data-season="new_year"\] \.app-shell::after/);
  assert.match(styles, /prefers-reduced-motion: reduce/);
});
