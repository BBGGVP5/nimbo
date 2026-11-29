# iOS and desktop shared UI first pass Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Restore a functional compact connection control on iOS/shared desktop UI and avoid repeated heading measurement on live state updates.

**Architecture:** The Compose common UI owns both control layouts and the selector. The iOS bridge persists the choice in NSUserDefaults and includes it in backups; desktop render/interaction tests exercise the shared UI. This does not create a native desktop VPN engine.

**Tech Stack:** Kotlin Multiplatform Compose, Swift, Gradle desktop tests.

---

### Task 1: Shared compact control

**Files:** `shared/src/commonMain/kotlin/com/danila/nimbo/shared/ui/NimboUniversalComponents.kt`, `shared/src/commonMain/kotlin/com/danila/nimbo/shared/ui/NimboSettingsScreen.kt`, `shared/src/desktopTest/kotlin/com/danila/nimbo/shared/ui/NimboRedesignInteractionTest.kt`

- [x] Change the existing desktop interaction assertion so `classic` stays circular and `compact` is a wide labeled action; run `:shared:desktopTest` and confirm red.
- [x] Add an appearance switch with key `connectStyle`, and render a compact button using the same state and toggle callback as the circular control.
- [x] Run `:shared:desktopTest`; require successful click behavior in both modes and no regressions.

### Task 2: iOS persistence and backup

**Files:** `shared/src/iosMain/kotlin/com/danila/nimbo/shared/ui/IosComposeController.kt`, `iosApp/Nimbo/NimboApp.swift`, `iosApp/Nimbo/NimboBackup.swift`

- [x] Accept only `classic` or `compact` in `applyAppearanceChange`, save the key, and load it in both iOS state construction paths.
- [x] Stop deleting the setting on iOS launch and include it in file backups.
- [x] Validate source references and run the existing source checks; historical preview-parity script fails by design on restored compact mode, and detects pre-existing VpnController changes. iOS binary build needs macOS/Xcode.

### Task 3: Reduce redundant composition work

**Files:** `shared/src/commonMain/kotlin/com/danila/nimbo/shared/ui/NimboUniversalComponents.kt`

- [x] Cache measured heading width by title, style, and text measurer so speed/ping state changes do not remeasure it.
- [x] Re-run desktop rendering and interaction tests.

### Scope notes

- A production desktop application and VPN/TUN implementation are not present in this repository and are a separate deliverable.
- iOS and desktop runtime VPN performance cannot be claimed from UI tests alone; this pass targets measurable Compose work and UI parity.
