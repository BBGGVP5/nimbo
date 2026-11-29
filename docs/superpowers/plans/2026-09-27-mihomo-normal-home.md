# Mihomo Home Parity Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [x]`) syntax for tracking.

**Goal:** Show a selected Mihomo node/group and subscription on Home with the same compact structure used for ordinary subscriptions.

**Architecture:** Keep the existing connection control and ordinary Home layout. Replace the Mihomo-only large card with a selected-server row and a standard subscription card; use the saved Mihomo group choice and ping cache without pretending that the one persisted profile marker is a real server.

**Tech Stack:** Kotlin, Jetpack Compose, JUnit, Gradle Android.

---

### Task 1: Select the Home subscriptions

**Files:** Modify `app/src/main/java/com/danila/nimbo/ui/screens/NimboMiniApp.kt`; test `app/src/test/java/com/danila/nimbo/ui/screens/MihomoHomeSubscriptionsTest.kt`.

- [x] Add `homeSubscriptionProfiles(profiles, selected)` returning the ordinary filtered list for a normal selection, or replacing the selected Mihomo profile's parent with the native profile (prepending a local YAML with no parent).
- [x] Test normal selection, companion replacement, and local YAML insertion with `:app:testDebugUnitTest`.

### Task 2: Restore the ordinary Home composition

**Files:** Modify `app/src/main/java/com/danila/nimbo/ui/screens/NimboMiniApp.kt`.

- [x] Render a compact Mihomo selected-server row with the same divider, icon/name/subtitle, saved latency and chevron as `WindowsSelectedServerBar`; its tap opens Mihomo profiles.
- [x] Render the shared "My subscriptions" heading, selected subscription card, and speed/memory widgets for Mihomo rather than a dedicated full-width card.
- [x] In `SubscriptionOverviewPanel`, use native inspection for actual proxy count, saved node/group for the expanded preview, and route ping/list actions to the Mihomo proxy screen; do not ping the marker server.
- [x] In `SubscriptionDetailsDialog`, accept an optional server-count override so Mihomo does not appear as one server.

### Task 3: Verify and deliver

**Files:** Android app outputs and `artifacts/`.

- [x] Run `:app:testDebugUnitTest :app:compileDebugAndroidTestKotlin :app:assembleDebug` with one Gradle worker.
- [x] Verify APK signature and `lib/arm64-v8a/libgojni.so`, copy the arm64 APK to a new filename in `artifacts/`, and do not install it on the device.

