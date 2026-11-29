# Connection Button Press Feedback Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Make tapping the VPN connection button visibly depress and rebound on Android, iOS Compose, and desktop without delaying the VPN action.

**Architecture:** Keep the action callback immediate. Android's existing button animation gains a brief click latch so short taps are visible; the shared Compose panel gets the same latch and continues to respect its motion setting.

**Tech Stack:** Kotlin, Jetpack Compose Multiplatform, Gradle.

---

### Task 1: Android main connection button

**Files:** Modify `app/src/main/java/com/danila/nimbo/ui/screens/HomeScreen.kt`.

- [x] Add remembered click-latch state and clear it after roughly 120 ms with `LaunchedEffect`.
- [x] Animate the existing `scale` toward 0.91 while held or latched, then spring back to 1.0.
- [x] Apply the scale to the visible circular face, not the clickable 240 dp hit target.
- [x] Run `:app:compileDebugKotlin` and check that the VPN callback still fires immediately.

### Task 2: Shared connection panel

**Files:** Modify `shared/src/commonMain/kotlin/com/danila/nimbo/shared/ui/NimboUniversalComponents.kt` and `NimboConnectionMotion.kt`.

- [x] Latch a short click in `NimboConnectionPanel` before invoking the existing toggle action.
- [x] Feed the held/latched state into `rememberNimboConnectionMotion`; preserve `navIconMotion` as the motion opt-out.
- [x] Use a stronger 0.91 pressed scale with spring rebound for both round and compact layouts.
- [x] Run shared compilation/tests and verify no VPN state semantics changed.
