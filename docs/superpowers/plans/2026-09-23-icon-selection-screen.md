# Icon selection screen implementation plan

**Goal:** Make Android icon selection compact, inset-safe, and clear about launcher presets versus custom shortcuts and notification artwork.

**Architecture:** Retain the existing public screen entry point and icon/preference managers. Keep a fixed safe-area header and two tabs; use existing artwork and the existing silhouette renderer. Screen-specific components own the responsive catalog and editor controls.

**Tech stack:** Kotlin, Jetpack Compose, existing Android icon renderers.

- [x] Inspect the two supplied screenshots, existing screen, header, and icon APIs. Snapshot the original screen under `.codex-tmp/core-selection-icon` before edits.
- [x] Update `app/src/main/java/com/danila/nimbo/ui/screens/AppIconSettingsScreen.kt`: safe insets outside scrolling; persistent header; preset/editor tabs; preserve import, colors, notifications, confirmation, and shortcut actions. Treat a shortcut request as pending, never as an installed icon.
- [x] Add `app/src/main/java/com/danila/nimbo/ui/screens/AppIconSelectionComponents.kt`: compact selected row, adaptive preset grid, actual silhouette choices from `renderShapePreview`, labeled controls with selection semantics, and an illustrative large-notification-artwork preview.
- [x] Review source and run static checks without Gradle, device installation, or UI launch. Document parent build and visual QA handoff in `docs/icon-selection-screen-redesign.md`.

Constraints: do not edit `NimboMiniApp.kt`, `PreferencesManager.kt`, VPN/core files, or any cloud/logo resources. The user approved the separate icon replacement during implementation; the branding task owns all asset changes. Existing caller signature stays unchanged. Full Android build and runtime visual verification belong to the parent task.
