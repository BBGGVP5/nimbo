# Wide desktop layout and iOS metrics batching Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Give the shared UI a proper wide-window navigation layout and reduce unnecessary iOS UI state publications during live VPN metrics polling.

**Architecture:** The shared Compose shell chooses a left navigation rail only when it owns navigation and the window is wide; iOS with its native tab bar is unchanged. The Swift metrics publisher sends duration and counters in one bridge call, so Kotlin emits one composed state instead of two per poll.

**Tech Stack:** Kotlin Multiplatform Compose, Kotlin/Native Swift bridge, desktop JVM render tests.

---

### Task 1: Desktop responsive navigation

**Files:** `shared/src/commonMain/kotlin/com/danila/nimbo/shared/ui/NimboAppShell.kt`, `shared/src/desktopTest/kotlin/com/danila/nimbo/shared/ui/NimboRedesignInteractionTest.kt`

- [x] Add a 1280×800 render/interaction test expecting a left-side navigation control, no bottom bar, and switching to Profiles; verify it fails before implementation.
- [x] Replace the central layout wrapper with a max-1080dp row that uses a 220dp rail at >=1280dp only when `showBottomBar=true`; retain the existing bottom navigation below that width.
- [x] Render the selected rail entry with the shared accent and accessible label; give wide content normal bottom padding rather than the mobile tab-bar reserve.
- [x] Run all desktop UI tests and inspect the wide-window screenshot.

### Task 2: iOS metrics publishing

**Files:** `iosApp/Nimbo/RootView.swift`, `shared/src/iosMain/kotlin/com/danila/nimbo/shared/ui/IosComposeController.kt`

- [x] Add a nullable duration label to `NimboUpdateIosMetrics` and copy it in the same `NimboUiState` update as counters and samples.
- [x] Replace the separate duration bridge call in `publishMetrics` with the new argument to the metrics call; preserve the old duration-only API for any other caller.
- [x] Check the Swift/Kotlin call sites with a focused source contract check and compile/test the shared desktop target. iOS binary compilation requires macOS/Xcode.

### Boundaries

- This is UI performance, not proof of VPN throughput improvement.
- A Windows native VPN/TUN engine and installable desktop package remain separate work.
