# Profile and Statistics UI Polish Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Make Mihomo profiles and proxy cards consistent, show the source subscription details and name, remove redundant UI space, and make statistics interactive.

**Architecture:** Keep persisted Mihomo IDs untouched; resolve display metadata from the parent subscription. Reuse the existing shared subscription-details dialog, constrain grid card geometry, and add local selection state to statistics. The later Nimbo Ping diagnostic follow-up also updates the native bridge and requires a rebuilt AAR.

**Tech Stack:** Kotlin, Jetpack Compose, Gradle, JUnit.

---

### Task 1: Subscription identity and details
**Files:** `app/src/main/java/com/danila/nimbo/ui/screens/MihomoProxiesScreen.kt`, `app/src/main/java/com/danila/nimbo/ui/screens/NimboMiniApp.kt`, `app/src/main/java/com/danila/nimbo/ui/screens/MihomoProfilesScreen.kt`
- [x] Inspect parent resolution and old generic names.
- [x] Show parent subscription name and description without helper text.
- [x] Reuse `SubscriptionDetailsDialog` for Mihomo profile information.
- [x] Resolve parent metadata on Home and use correct name in details.
- [x] Verify with Kotlin compilation and unit tests.

### Task 2: Equal-sized proxy cards and compact controls
**Files:** `app/src/main/java/com/danila/nimbo/ui/screens/MihomoProxiesScreen.kt`, `app/src/main/java/com/danila/nimbo/ui/screens/ProfilesScreen.kt`, `app/src/main/java/com/danila/nimbo/ui/screens/HomeScreen.kt`
- [x] Constrain card height and reserve a stable bottom action row.
- [x] Reduce redundant spacing in subscription/link blocks without hiding data.
- [x] Check Compose build.

### Task 3: Settings order and interactive statistics
**Files:** `app/src/main/java/com/danila/nimbo/ui/screens/NimboMiniApp.kt`, `app/src/main/java/com/danila/nimbo/ui/screens/SettingsScreen.kt`, `app/src/main/java/com/danila/nimbo/ui/components/TrafficCharts.kt`
- [x] Move Updates directly before About in both settings entry points.
- [x] Make each daily chart column selectable and display date/traffic details.
- [x] Make each per-app usage bar select/expand to upload/download detail.
- [x] Build and test the app; do not install on a device.

### Task 4: Follow-up Nimbo Ping diagnosis (new report)
**Files:** `app/src/main/java/com/danila/nimbo/ui/components/PingDiagnosticSummary.kt`, `app/src/main/java/com/danila/nimbo/network/NimboPingDiagnostics.kt`, `app/src/main/java/com/danila/nimbo/vpn/NimboPingService.kt`, `tools/native/mihomo-core/standalone_probe.go`
- [x] Inspect the linked subscription formats without retaining credentials.
- [x] Make existing per-node diagnostic report discoverable even before a result exists.
- [x] Use the single-node report to locate failure in the isolated Mihomo native call. Reproduce a Reality authentication refusal and auto-balancer connection timeouts on the desktop network, including with the full native parser. Do not assume the phone's LTE failure is the same as the desktop's.
- [x] Export only fixed native failure codes and core choice in a privacy-safe v2 report. Rebuild the four-ABI AAR and Android APK; do not install on the phone.
- [ ] Device-side recheck is still required to determine whether LTE fails with the same native reason; this is diagnostic work, not a claimed transport fix.

### Task 5: Core choice and navigation follow-up
**Files:** `app/src/main/java/com/danila/nimbo/ui/screens/NimboMiniApp.kt`
- [x] Distinguish missing/incompatible server from ready-to-connect state on Home.
- [x] Explain the selected core and route the action to the appropriate profile list.
- [x] Restore separation between Profiles header and search field.
- [x] Keep bottom navigation press feedback inside separated items and animate selection without overlapping ripples.
- [x] Rebuild and verify the final APK; do not install it.
