# Android icon selection screen redesign

Implemented on 2026-09-23. Scope is the Android icon screen only.

## Files

- `app/src/main/java/com/danila/nimbo/ui/screens/AppIconSettingsScreen.kt`: screen state/actions, inset-safe fixed header and tabs, separate custom editor, preset alias readback.
- `app/src/main/java/com/danila/nimbo/ui/screens/AppIconSelectionComponents.kt`: compact current-preset row, adaptive lazy gallery, responsive labeled choices, color swatches and notification artwork illustration.
- `docs/superpowers/plans/2026-09-23-icon-selection-screen.md`: implementation plan.
- This document: verification and integration notes.

Original screen snapshot: `.codex-tmp/core-selection-icon/AppIconSettingsScreen.before-20260923-215048.kt`. The same directory contains the screen diff and standalone Kotlin syntax parser used for verification.

## Behavior

The shared `NimboSubPageHeader` stays fixed above the two tabs. `safeDrawingPadding()` is applied on the root outside either scrolling body, respecting already-consumed host insets and landscape cutouts. The content is centered with a maximum width of 720 dp. Bottom content padding includes `LocalFloatingNavHeight`.

The default **Готовые** tab shows a 52 dp current icon and a lazy grid with a minimum cell width of 88 dp, increasing with font scale. It uses `AppIconManager.ICON_OPTIONS` and retains preset confirmation. No large outer section panel wraps the gallery.

The **Конструктор** tab retains image import/replacement/removal, the imported-image toggle, all persisted shapes/styles/colors, the full background palette dialog, shortcut add/update, and the notification-artwork preference. Inapplicable cloud/color controls are hidden while imported artwork is enabled. Preview rendering is deferred until this tab is visible.

Shape choices now call the existing `CustomAppIconManager.renderShapePreview`, which uses the actual export paths, rather than applying the same adaptive mask to all thumbnails. Each shape and cloud style has a visible label and selected semantics. The main shortcut preview still uses the system adaptive-mask renderer. The copy explains that a launcher can crop the artwork.

Custom shortcuts are explicitly separate from the application's preset alias. `REQUESTED` reports a request sent to the launcher, never installation success; actions remain retryable after cancellation or rejection. Shortcut presence is reread on resume and after each action. Busy actions are disabled and report exceptions without swallowing coroutine cancellation.

`AppIconManager.getCurrentIconIndex()` currently returns `-1` whenever a pinned custom shortcut exists. The screen reads the actual preset aliases locally, so a valid preset remains selected and no `-1` is written to `selectedAppIcon` merely because a shortcut exists. The shared manager is unchanged.

Notification copy describes only the large artwork, with the illustration placed on the right. Turning the switch off shows the existing default notification artwork. It makes no claim that the full-color bitmap changes Android's monochrome status-bar/small notification icon.

## Verification and remaining visual checks

- Both edited Kotlin sources parsed successfully with the cached Kotlin **2.3.20** PSI parser: **0 syntax errors**. This is syntax validation, not Android compilation or type checking.
- Reviewed all existing preference writes, icon-manager method signatures, preset alias behavior, caller signatures, and notification large/small icon usage. The public `AppIconSettingsScreen(onNavigateBack)` and `AppIconResourceImage` interfaces are unchanged; the shared resource renderer is preserved verbatim.
- Source files passed UTF-8, trailing-whitespace, and replacement-character checks.
- No Gradle build or Android tests were run, so the parent task should perform its normal build and existing icon tests after integrating its parallel changes. No device install or UI launch was performed.
- Runtime visual verification remains outstanding: status/cutout clearance, pinned header, 320/360/600 dp widths, landscape/split screen, large fonts, dark/light themes, TalkBack selection, and system back navigation. In particular, verify final artwork after the separate branding task updates resources.
- Shortcut mask/cropping, launcher confirmation behavior, and notification artwork placement can vary by launcher/Android skin; the previews are illustrative.
- Exercise preset confirmation/cancellation with an existing pinned shortcut; canceled pin requests must remain retryable. Exercise import/cancel/remove, all six shapes, both color palettes, and notification enable/disable.

No parent callsite changes are required. No changes were made to `NimboMiniApp.kt`, `PreferencesManager.kt`, VPN/core files, icon managers, or cloud/logo assets. A separate branding task owns the user's approved icon replacement; this screen uses the existing canonical resource references.
