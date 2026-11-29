# Mihomo Notification and Compact Connect Button Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Show the real Mihomo profile name in the VPN notification, offer a compact Home connect control, remove the temporary connection-report UI, and verify the production source in a release build.

**Architecture:** Resolve a subscription-backed Mihomo display title from the matched profile and parent subscription, not from its synthetic server marker. Use the existing compact `NimboConnectionControl` and a persisted preference shared by Home and Appearance. Remove the temporary connection report and its instrumentation without changing native connection handling. Both Android build types consume the same main source; release signing is separate.

**Tech Stack:** Kotlin, Jetpack Compose, Android NotificationCompat, JUnit, Gradle.

---

### Task 1: Notification title and layout

**Files:** `app/src/main/java/com/danila/nimbo/utils/NotificationManager.kt`, `app/src/main/java/com/danila/nimbo/vpn/MyVpnService.kt`, new pure title policy and its test.

- [x] Test generic `Mihomo 1` profile markers resolving to the parent subscription display name, with custom names preserved.
- [x] Resolve and cache the correct profile name on connection and sticky recovery.
- [x] Use the Mihomo profile name as notification title and a concise core/status/time/speed line as content, preserving regular server titles.

### Task 2: Compact Home control

**Files:** `PreferencesManager.kt`, `NimboMiniApp.kt`, `UniversalAppearanceContent.kt`.

- [x] Persist a compact-control toggle, default off, and reflect external preference updates.
- [x] Add a visible Appearance setting and apply it to the Home connect control using existing compact rendering.

### Task 3: Remove temporary report and verify

**Files:** `NimboMiniApp.kt`, `MihomoManager.kt`, `MyVpnService.kt`, `MihomoConnectionReport.kt` and its unit test.

- [x] Remove copy-report action, report storage and instrumentation; retain safe native failure codes.
- [x] Run Android unit tests and assemble debug and release APKs.
- [x] Inspect package IDs, ABI and release signing; never install to the user's phone. Release is unsigned without the original keystore.
