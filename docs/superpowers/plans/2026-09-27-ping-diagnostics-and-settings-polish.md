# Ping diagnostics and settings polish Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking. This checkout has no Git metadata, so no commits can be made here.

**Goal:** Make unsuccessful Mihomo GET checks distinguishable from node reachability, and make the ping settings and accent selection readable on a phone.

**Architecture:** Preserve Nimbo Ping as an end-to-end HTTP GET via a named outbound; do not silently substitute a direct TCP connect. Record safe, bounded diagnostic outcomes without subscription data, then show a reason instead of a blanket “no response”. Use compact, ping-specific Compose controls rather than changing shared settings controls, and preview the applied accent using the current theme tokens.

**Tech Stack:** Kotlin/Compose, Android isolated ping service, Go Mihomo adapter, JUnit/Go test, Gradle.

---

### Task 1: Diagnose Mihomo ping accurately

**Files:** `app/src/main/java/com/danila/nimbo/network/NimboNodePing.kt`, `app/src/main/java/com/danila/nimbo/vpn/NimboPingService.kt`, `app/src/main/java/com/danila/nimbo/ui/screens/MihomoProxiesScreen.kt`, `tools/native/mihomo-core/standalone_probe.go`, `tools/native/mihomo-core/standalone_probe_test.go`.

- [x] Confirm the attached template uses Google as its group health URL and that TCP host:port reachability is not equivalent to GET via the outbound.
- [x] Test GET through a named outbound and rejected HTTP status; native failures are stable codes without request data.
- [x] Return a bounded result type from the isolated probe to distinguish GET failure, non-2xx health response and missing physical network; retain `-1` for legacy callers.
- [x] Show a safe reason for a failed GET instead of claiming the proxy endpoint is down; keep group/provider entries separate from tested nodes.
- [x] Run native Go tests and Android unit tests.

### Task 2: Compact ping settings without overlap

**Files:** `app/src/main/java/com/danila/nimbo/ui/screens/NimboMiniApp.kt`, `app/src/main/java/com/danila/nimbo/ui/components/PingValueContent.kt`, Android UI tests for ping settings.

- [x] Add one short plain-language subtitle to each protocol, replacing the long Socket.connect hint.
- [x] Use compact selection rows for protocol and a two-column display-mode grid with representative visual samples.
- [x] Place three short, equally sized URL preset chips below the text field with explicit spacing so they cannot overlap.
- [x] Compile Android UI tests and run local unit tests.

### Task 3: Applied accent preview

**Files:** `app/src/main/java/com/danila/nimbo/ui/screens/UniversalAppearanceContent.kt` and its UI test.

- [x] Add a small preview using `LocalNebulaColors.current.accent`, a sample connect control and a sample latency chip; draft color changes before Apply.
- [x] Compile and constrain the Compose hierarchy for narrow widths. Device rendering remains unverified by request.

### Follow-up: selection and saved Mihomo ping

- [x] Keep the Profiles node choice and Home selection in sync; show a core mismatch prompt rather than a stale Xray ping.
- [x] Remove the approximate glyph from Nimbo Ping labels while retaining the documented GET-derived calculation.
- [x] Persist Mihomo node delay per stable subscription, endpoint fingerprint and health URL until that node is checked again; discard failed rechecks without losing unchanged nodes after subscription refresh.
- [x] Add an independent per-node Nimbo Ping action; keep the group-wide action separate and retain each previous value while its new check runs.
- [x] Re-run Android and shared unit tests after these changes.

### Task 4: Package and verify

- [x] Rebuild and verify the four-ABI AAR, then promote the hash-checked output.
- [x] Run `:app:assembleDebug :app:testDebugUnitTest :app:compileDebugAndroidTestKotlin :shared:allTests`; verify APK signature and bundled native library through Gradle merge/strip intermediates.
- [x] Copy a uniquely named arm64 APK to `artifacts/`. Do not install it on the phone.
