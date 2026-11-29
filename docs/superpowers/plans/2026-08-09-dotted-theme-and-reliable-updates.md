# Dotted Theme and Reliable Updates Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Replace the overloaded decorative background with calm, readable motion; add a coherent Dotted theme to Android and Desktop; make Android update detection and background notifications reliable for both new versions and additional artifacts in the same release.

**Architecture:** Android keeps palette, element style, and background motion independent. A single deterministic Canvas renderer provides motion for the app surface and the post-update screen. Desktop mirrors the Dotted visual language through CSS variables and a `data-ui-style` attribute. Update checks use WorkManager as the durable source of truth while foreground checks report failure separately and trigger catch-up work instead of silently swallowing it.

**Tech Stack:** Kotlin, Jetpack Compose, WorkManager, Android notification APIs, React, TypeScript, CSS, Tauri desktop shell.

---

## 1. Define the visual language and wire the Android selection

- [x] Keep `BackgroundStyleMode` and `BackgroundPaletteMode` separate in `app/src/main/java/com/danila/nimbo/ui/theme/Theme.kt`.
- [x] Update `app/src/main/java/com/danila/nimbo/ui/components/NimboBackgroundMotion.kt` so Material You renders an expressive tonal field of rounded shapes and Dotted renders a sparse, orderly dot matrix with a travelling emphasis pulse.
- [x] Ensure `app/src/main/java/com/danila/nimbo/ui/screens/NimboMiniApp.kt` exposes both effects in the existing appearance selector with previews, without changing the selected colour palette.
- [x] Verify the motion honors the existing animation/reduced-motion toggles.

## 2. Rebuild the update completion backdrop

- [x] Replace the isolated ribbon implementation in `app/src/main/java/com/danila/nimbo/ui/components/PostUpdateDialog.kt` with a quiet update backdrop made of independently timed, rounded diagonal signal segments.
- [x] Give each segment a fixed lane, duration, and phase so segments never merge, cover the screen naturally, and move smoothly from left to right.
- [x] Use a Material You-specific tonal motif rather than emoji noise, and respect reduced-motion and background-animation preferences.
- [x] Keep the success content, animated checkmark, and one-shot celebration intact without recreating the completion screen.

## 3. Make Android update discovery and notification delivery observable and durable

- [x] In `app/src/main/java/com/danila/nimbo/network/UpdateWorkScheduler.kt`, make foreground/background catch-up requests durable without replacing a running check, and enqueue an immediate connected-network check when appropriate.
- [x] In `app/src/main/java/com/danila/nimbo/network/UpdateWorker.kt` and `UpdateManager.kt`, preserve retry behaviour for failed API checks and post notifications for every distinct artifact identity, including a changed asset in the same release.
- [x] In `app/src/main/java/com/danila/nimbo/ui/screens/NimboMiniApp.kt` and `UpdateScreen.kt`, show a clear transient error/retry state when a foreground check fails; do not write a successful last-check timestamp on a failed request.
- [ ] Add or update pure-policy tests under `app/src/test/java/com/danila/nimbo/network/` for artifact notification eligibility and catch-up scheduling semantics.

## 4. Add the matching Desktop Dotted interface

- [x] Extend appearance state and defaults in `C:\Users\Danila\Desktop\nimbo-app-main\apps\ui\src\lib\appearance.ts` with a Dotted option that does not alter the selected theme/accent colour.
- [x] Add a selectable Dotted interface tile in `apps/ui/src/pages/Settings.tsx` and activate it in `apps/ui/src/App.tsx` through `data-ui-style`/`data-background` attributes.
- [x] Add the design tokens, dot grid, soft travelling LED pulse, and reduced-motion fallback in `apps/ui/src/styles.css`.
- [x] Preserve existing theme, custom background, and contrast settings when Dotted is selected or unselected.

## 5. Verify the two applications

- [x] Run `./gradlew.bat :app:compileDebugKotlin :app:testDebugUnitTest` in `C:\Users\Danila\AndroidStudioProjects\Nimbo`.
- [x] Run `npm run build` in `C:\Users\Danila\Desktop\nimbo-app-main\apps\ui`.
- [x] Review resulting diffs and report the changed Android/Desktop files and any platform limitations.
