# Manga Cross-Platform Style Parity Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox to track completion.

**Goal:** Make Manga a complete interface style—rather than only a background and card border—across Android, the shared iOS UI, and Desktop.

**Architecture:** Define one style contract per platform at the shared primitive/theme layer, then route screen-specific cards, buttons, fields, filters, switches, selection states, and navigation through those primitives. Manga uses opaque ink-paper surfaces, 2–4 dp/px corners, a warm high-contrast outline, a subtle accent wash for selection, and no glass gradients or pill geometry except where the semantic shape must remain circular.

**Tech Stack:** Kotlin + Jetpack Compose (Android), Kotlin Multiplatform Compose (iOS shared UI), React 19 + TypeScript + CSS (Desktop/Tauri), Gradle, Vite.

---

### Task 1: Add Android Manga primitives

- [x] Add Manga-aware shape, container, border, and switch primitives in `app/src/main/java/com/danila/nimbo/ui/components/MangaStyle.kt`.
- [x] Make `app/src/main/java/com/danila/nimbo/ui/components/GlassCard.kt` and `app/src/main/java/com/danila/nimbo/ui/components/BottomBar.kt` use the same Manga surface/selection contract.
- [x] Update `app/src/main/java/com/danila/nimbo/ui/components/SettingsComponents.kt` so settings sections, icon frames, fields, and switches inherit Manga geometry and outline.
- [x] Update `app/src/main/java/com/danila/nimbo/ui/components/TopSnackbars.kt` and the shared profile icon button in `app/src/main/java/com/danila/nimbo/ui/screens/ProfilesScreen.kt` so notifications and action buttons do not retain glass styling.

### Task 2: Convert the Android screens shown in the report

- [x] Replace hard-coded rounded Material surfaces in `app/src/main/java/com/danila/nimbo/ui/screens/AppProxySettingsScreen.kt` with Manga-aware shapes, borders, selected rows, fields, chips, and checkboxes.
- [x] Replace hard-coded rounded Material surfaces in `app/src/main/java/com/danila/nimbo/ui/screens/LogsScreen.kt` with Manga-aware search, action, filter, list, badge, and checkbox styling.
- [x] Replace hard-coded rounded Material surfaces and switches in `app/src/main/java/com/danila/nimbo/ui/screens/CrossPlatformSyncScreen.kt` with Manga-aware cards, segmented controls, device actions, and selection states.
- [x] Replace glass gradients/pills in `app/src/main/java/com/danila/nimbo/ui/screens/NotificationHistoryScreen.kt` with Manga-aware summary, filters, metrics, event cards, and destructive actions.
- [x] Verify the appearance/settings path in `app/src/main/java/com/danila/nimbo/ui/screens/NimboMiniApp.kt` and `app/src/main/java/com/danila/nimbo/ui/screens/AppearanceSettingsScreen.kt` uses the same selection geometry.

### Task 3: Complete the shared iOS Manga component set

- [x] Extend `shared/src/commonMain/kotlin/com/danila/nimbo/shared/ui/NimboDesignSystem.kt` with style-aware controls for icon buttons, link buttons, pills, checkboxes, and switches.
- [x] Make `shared/src/commonMain/kotlin/com/danila/nimbo/shared/ui/NimboAppShell.kt` use Manga navigation geometry and selection states without a glass underlay.
- [x] Route hard-coded shapes in `NimboHomeScreen.kt`, `NimboProfilesScreen.kt`, `NimboRoutingScreen.kt`, `NimboSettingsScreen.kt`, and `NimboStatsScreen.kt` through the shared style primitives.

### Task 4: Complete Desktop Manga coverage

- [x] Extend `C:/Users/Danila/Desktop/nimbo-app-main/apps/ui/src/styles.css` so Manga normalizes all page surfaces, dialogs, cards, controls, filters, switches, notifications, sync panels, routing rows, server rows, and selected states—not only generic `.glass` and `.btn` classes.
- [x] Add Manga coverage for utility-class-heavy controls using semantic page/container selectors while preserving layout and accessibility.
- [x] Extend `C:/Users/Danila/Desktop/nimbo-app-main/apps/ui/src/tray-menu/tray-menu.css` so the tray follows the same ink-paper style.

### Task 5: Verify all three targets

- [x] Run Android Kotlin compilation and relevant unit tests from `C:/Users/Danila/AndroidStudioProjects/Nimbo`.
- [x] Run shared desktop compilation/tests as a Windows-side check of common Compose code; record that native iOS linking still requires macOS.
- [x] Run `npm run build` in `C:/Users/Danila/Desktop/nimbo-app-main/apps/ui`.
- [x] Review diffs for accidental changes and report the exact files and any platform verification limits.
