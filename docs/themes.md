# Seasonal themes

Nimbo has one seasonal pack in 1.4.0: **New Year** (`new_year`). It is an
overlay on top of the light/dark choice — not a separate palette index — so
`System / Light / Dark / OLED` keep working exactly as before, and turning the
pack off restores the untouched default colours.

## Canonical source

`themes/new-year.json` is the only place tokens are defined. Two mirrors are
checked against it on every run of `tools/perf/check-theme-contrast.py`:

| Platform | Mirror | Consumer |
| --- | --- | --- |
| Android, iOS | `shared/src/commonMain/kotlin/com/danila/nimbo/shared/ui/NewYearTheme.kt` | Compose UI (`NimboAppearance`, `NewYearBackdrop`) |
| Desktop (React shell) | `apps/ui/src/lib/newYearTheme.ts` | `visualTheme.ts`, Settings, CSS backdrop |

The gate fails when a mirror drifts from the JSON or when any text/surface pair
drops below the WCAG 4.5:1 threshold. Current lowest pairs: light
`accentIce` on `soft` 4.87:1, light `textSecondary` on `soft` 5.75:1, dark `red`
on `soft` 6.73:1.

## Role set

Every pack defines these roles for **dark** and **light**:

| Role | Usage |
| --- | --- |
| `background`, `backgroundDeep` | canvas and the deepest gradient stop |
| `surface`, `surfaceStrong` | cards, sheets, raised groups |
| `control` | inputs, toggles, segmented controls |
| `soft` | chips, badges, secondary fills |
| `border` | 1 px outlines and dividers |
| `text`, `textSecondary` | body and supporting copy |
| `accent` | primary action, selection, focus ring |
| `accentIce` | secondary highlight, links, garland lights |
| `green`, `amber`, `red` | status roles (connected / warning / error) |
| `gradient` | three canvas stops for the backdrop |
| `garland`, `snow` | decoration only, never text |

Accent precedence is unchanged: provider theme → user accent → seasonal accent
only while the accent is still the untouched default. A colour the user or a
subscription picked always wins.

## Season window

The hint appears from **December 1 through January 15 inclusive** and only
while the pack is off. Dismissing or enabling it stores a flag so it does not
return that season. The rule is pure integer math in three places that must
stay identical:

- Kotlin: `isNewYearSeason(month, day)` (`NewYearTheme.kt`)
- TypeScript: `newYearSeasonActive(date)` (`newYearTheme.ts`)
- Android: `NewYearSeasonTest`; iOS passes `NSCalendar` month/day into the
  shared function; desktop passes `new Date()`.

## Storage

| Platform | Key |
| --- | --- |
| Android | `seasonal_theme`, `seasonal_hint_dismissed` (`PreferencesManager`) |
| iOS | `com.nimbo.appearance.seasonalTheme`, `com.nimbo.appearance.seasonalHintDismissed` (`NSUserDefaults`, synced/backed up by `NimboBackup`) |
| Desktop | `seasonal_theme` in `AppPreferences` (Rust serde, `"default"` when absent); hint dismissal in `localStorage` |

Only the literal strings `default` and `new_year` are stored; anything else is
normalised to `default` on read.

## Reduced motion and OLED

- Snow and garland drift respect Reduce Motion / reduced-motion media queries
  and fall back to a static frame.
- With `OLED` selected the canvas stays pure black; the pack still owns
  surfaces, text and accents, so contrast does not regress.

## egui desktop mapping (Phase 8)

The Rust shell compiles the same JSON with `include_str!("../../themes/new-year.json")`
and maps roles as follows, so the native window matches the React shell and
mobile:

| egui target | Token |
| --- | --- |
| `Visuals.panel_fill` | `surface` |
| `Visuals.window_fill` | `surfaceStrong` |
| `Visuals.faint_bg_color` | `soft` |
| `Visuals.extreme_bg_color` | `backgroundDeep` |
| `Visuals.window_stroke.color` | `border` |
| `Visuals.widgets.noninteractive.fg_stroke.color` | `text` |
| `Visuals.widgets.inactive.weak_bg_fill` | `control` |
| `Visuals.selection.bg_fill` | `accent` |
| `Visuals.selection.stroke.color` | `accentIce` |
| `Visuals.hyperlink_color` | `accentIce` |
| backdrop mesh stops | `gradient[0..3]` |
| snow/garland particles | `snow`, `garland` |

The desktop preference is the same `seasonal_theme` string, so switching the
pack in either shell writes a value the other reads after restart.
