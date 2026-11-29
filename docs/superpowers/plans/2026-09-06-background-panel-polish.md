# Background panel polish Implementation Plan

> **For agentic workers:** Execute inline; executing-plans is unavailable. Keep VPN and worker scheduling unchanged.

**Goal:** Match Android background health to existing settings and remove the opaque server-list backing, then build a fresh IPA without publishing a release.

**Architecture:** Keep health inspection/history/actions intact. Use GlassCard and style-aware control shapes for a compact expandable header, status rows and history. Server lazy items use theme panelFill instead of opaque surface; iOS already uses nimboControlSurface and must retain it.

**Tech Stack:** Kotlin, Compose, Gradle, GitHub Actions/Xcode.

- [x] Back up `BackgroundHealthPanel.kt` and `NimboMiniApp.kt` before editing.
- [x] Replace the text-only header with a 42.dp battery icon, title/status column and expand chevron. Use titleMedium/SemiBold for titles and bodySmall for descriptions. Replace bare text buttons with full-width 48.dp-minimum icon actions. Group notifications/battery/history with dividers, no forced fixed text heights. Preserve ON_RESUME refresh and all existing Android settings intents.
- [x] In `WindowsProfilesList` change `.background(nebulaColors.surface)` to `.background(nebulaColors.panelFill)`. Keep lazy row keys, shape clipping and selected overlay unchanged. Do not add per-row blur, animation or touch deformation.
- [x] Run `./gradlew.bat :app:compileDebugKotlin :app:testDebugUnitTest :shared:desktopTest --console=plain`; resolve compilation errors. Check emulator availability for actual visual verification; do not claim device tests when unavailable.
- [x] Inspect shared iOS server rendering: it already uses the correct styled surface; no shared/iOS changes needed. Validate bundle contract and dispatch the existing workflow on commit `2936771`, run `33990068271`, without changing remote source or publishing a release. Download verification remains below.
- [x] Delete only the downloaded and verified temporary IPA Actions artifact. Provide the new IPA and clearly separate compilation checks from device validation. Run 33990068271 succeeded, build 159 downloaded and verified; artifact 9976519091 deleted, local IPA retained.
