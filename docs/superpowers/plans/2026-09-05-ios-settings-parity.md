# iOS settings parity Implementation Plan

> **For agentic workers:** Execute inline in this task; preserve unrelated Android/Desktop changes. Required execution skills are not installed, so use the available editing and verification tools directly.

**Goal:** Separate iOS subscription refresh from VPN permission handling and port working Android appearance settings to shared UI and the native navigation bar.

**Architecture:** Keep platform networking and VPN lifecycle in Swift. Persist validated appearance values in NSUserDefaults and expose them through the existing Compose state bridge. Use composition-local colors/dimensions rather than changing process-global colors.

**Tech Stack:** SwiftUI, NetworkExtension, Kotlin/Compose Multiplatform, Gradle desktop tests.

---

## Task 1: Subscription refresh

- [x] Remove `vpn.stageConfiguration` from both refresh handlers; call it in `VpnController.connect()` using `repository.stagingData(for: selected)` before starting the tunnel.
- [x] Recover source from stored profile JSON; commit response metadata only after `importPayload` succeeds.
- [x] Add refresh progress/duplicate-tap guards and a visible explanation when VPN is active.
- [ ] Verify: refresh without VPN permissions; refresh invalid response preserves current metadata; reconnect uses new server configuration. Native execution requires macOS/device and cannot be claimed from Windows.

## Task 2: Appearance runtime

- [x] Create `shared/src/commonMain/kotlin/com/danila/nimbo/shared/ui/NimboAppearance.kt` with bounded appearance settings and theme color resolution.
- [x] Add tests for bounded values, light/dark/OLED palettes and invalid custom colors to `shared/src/commonTest/kotlin/com/danila/nimbo/shared/ui/NimboAppearanceTest.kt`; run `./gradlew.bat :shared:desktopTest`.
- [x] Wire theme, accent, brightness, transparency, corners and text scale through `NimboAppShell`, `NimboDesignSystem`, `IosComposeController` and `NimboTabBar`. Ensure Manga selected controls have opaque paper fill.

## Task 3: Settings controls and persistence

- [ ] Port Android section layout: interface style; connection style; independent background color/effect grids; detail controls with reset; theme; accent; text.
- [x] Bind implemented controls to persistent values and live rendering. Keep unsupported platform controls out of the active UI.
- [x] Include new settings in backup/restore. Document remaining Android-only features and unfinished parity explicitly instead of claiming the whole settings screen is ported.

## Verification

- [x] Run shared compilation/tests; fix compilation failures and rerun affected checks. Final run: 22 tests, zero failures/errors; Android Kotlin compilation successful.
- [x] Inspect native Swift changes for state/permission ordering. No release published or built. Native compilation/device checks remain unverified on Windows.
- [ ] Device acceptance: switch every style and theme, check native bar + selected controls; restart and verify persistence; test largest text size and subscription refresh with/without active VPN.
