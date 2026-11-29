# Mihomo Bypass Startup Diagnostics Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Prevent indefinite Mihomo connecting UI, preserve a safe startup failure stage, and diversify connection captions. This does not claim to repair a subscription-specific bypass route without its configuration or device log.

**Architecture:** Bound the cancellable Mihomo startup at the VPN service's existing cycle deadline. Report fixed stage/code labels rather than exception text that may contain private subscription data. Keep decorative caption changes independent of VPN state.

**Tech Stack:** Android Kotlin, Kotlin coroutines, Jetpack Compose, Gradle unit tests.

---

### Task 1: Bounded startup and safe failure stage

**Files:** `app/src/main/java/com/danila/nimbo/vpn/MyVpnService.kt`, `app/src/main/java/com/danila/nimbo/vpn/MihomoManager.kt`, `app/src/test/java/com/danila/nimbo/vpn/MihomoManagerTest.kt`

- [x] Add focused tests for timeout budget and fixed-code failure formatting.
- [x] Run `:app:testDebugUnitTest` to see failing tests (missing helpers before implementation).
- [x] Bound `MihomoManager.connect` by remaining cycle time and cancel native start on timeout; never claim tunnel readiness after cancellation.
- [x] Record startup stage and bounded native code, not remote address or raw exception.
- [x] Run focused and full Android unit tests.

### Task 2: Connection captions

**Files:** `app/src/main/java/com/danila/nimbo/ui/components/NimboOperationPhrase.kt`, `shared/src/commonMain/kotlin/com/danila/nimbo/shared/ui/NimboBusyCaption.kt`, their existing tests.

- [x] Extend short Russian/English caption variants without progress or ETA claims.
- [x] Assert variety and no progress values in tests.
- [x] Run Android and shared tests.

### Task 3: Build and report

- [x] Assemble Android debug and release APKs without installing either on a device.
- [x] Verify package/ABI/signature of debug APK.
- [x] Report that bypass route connectivity still needs a device log or redacted YAML if not reproduced locally.
