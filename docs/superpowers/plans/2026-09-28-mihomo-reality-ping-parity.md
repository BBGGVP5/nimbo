# Mihomo Reality Ping Parity Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Determine why a VLESS/Reality node that the user reports working in Mihomo VPN fails a new isolated Nimbo Ping dial, and fix only a demonstrated app-side divergence.

**Architecture:** The standalone probe must keep its own process, physical-network binding, socket protection and one-node GET; it must not start VPN or try a different node. Compare the native construction and DNS route with the running-session `nimboDelay` path. Use the user's subscription only for transient local experiments, never in fixtures, logs, APK diagnostics, or committed source.

**Tech Stack:** Go 1.27.1, Mihomo v1.19.31, Kotlin/Android, JUnit, Gradle, gomobile.

---

### Task 1: Reproduce and isolate the failure

**Files:** `tools/native/mihomo-core/standalone_probe.go`, `tools/native/mihomo-core/runtime.go`, `tools/native/mihomo-core/android_runtime.go`, `app/src/main/java/com/danila/nimbo/ui/screens/MihomoProxiesScreen.kt`

- [x] Use diagnostic v2 to identify Reality authentication refusal before GET for one concrete VLESS node and a distinct dial failure for another node.
- [x] Verify YAML and share-link endpoint, UUID, Reality public key/short ID, SNI, fingerprint and flow agree without printing or saving their values.
- [x] Run the same node through an independent Xray client on the same host/network: Xray returned HTTP 204 while pinned Mihomo reported Reality authentication failure.
- [x] Compare the pinned Mihomo REALITY ClientHello with bundled Xray: Mihomo sent legacy version 1.8.2 with an 8-byte timestamp; Xray sent version 26.9.9 with a 4-byte timestamp. A transient patched Mihomo probe succeeded for the same node without changing its YAML or DNS.

### Task 2: Regression test and minimal correction

**Files:** `tools/native/mihomo-core/mihomo-reality-client-version.patch`, `scripts/ci/prepare-mihomo-merged.py`, `scripts/ci/test-ios-mihomo-source.py`

- [x] Rule out the fingerprint, host DNS and hybrid key-exchange variants; only the REALITY client-version layout change made the failing node succeed in the transient live test. No subscription credentials were committed.
- [x] Add a narrowly scoped, fail-closed source patch that matches the bundled Xray REALITY ClientHello layout. Preserve the existing one-node probe and GET/status semantics.
- [x] Verify the staged patch scope, run source-verifier tests and the merged native host suite. Four autobаlancer nodes still timed out on the test host; their Android dial failure is not claimed fixed.

### Task 3: Package and verify only a real fix

**Files:** `app/libs/libxray.aar`, `app/src/main/java/com/danila/nimbo/vpn/NimboPingService.kt`

- [x] Run `scripts/ci/build-libxray-mihomo-android.ps1 -Build` with Git gzip on PATH, verify the four-ABI AAR, preserve the previous AAR, then promote it.
- [x] Run `:app:testDebugUnitTest :app:assembleDebug :app:assembleRelease`, verify the debug APK signature and arm64 native library, and provide the APK without installing it on the phone.
