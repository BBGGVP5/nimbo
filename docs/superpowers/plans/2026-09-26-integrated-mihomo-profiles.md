# Integrated Mihomo Profiles Implementation Plan

> **For agentic workers:** Execute these tasks in order in the current workspace. Preserve existing native lifecycle guards and never install the APK on a device.

**Goal:** Replace the separate YAML dashboard with core-aware subscription/group browsing, add configurable encrypted cloud backup, and investigate the actual subscription admission failure without weakening routing semantics.

**Architecture:** Reuse the generation-bound Mihomo controller in a new compact Profiles surface. Separate transport/storage for cloud snapshots from UI, with explicit upload/download and authenticated encryption. Preserve original subscription documents and fail closed for unsupported process rules until Android flow ownership is correctly implemented.

**Tech Stack:** Kotlin/Compose, OkHttp, Android Keystore, AES-GCM, Go/Mihomo, Gradle.

### Task 1: Core-aware Profiles
- [x] Expose the existing controller internally; add a small graph projection with tests for hidden groups, offline members, live members and selection.
- [x] Build group tabs, two-column proxy cards, search, subscription selection, refresh and delay actions in `MihomoProxiesScreen.kt`.
- [x] Route core-aware Profiles to this surface and remove the separate YAML navigation entry. Keep technical import only in overflow.
- [x] Verify compilation and graph tests; check rendering where available.

### Task 2: Cloud snapshots
- [x] Implement explicit encrypted WebDAV upload/download with HTTPS, bounded responses, no cross-origin redirects and conflict-safe conditional writes.
- [x] Store credentials using Android Keystore, not ordinary preferences. Import only after decryption and schema validation; preserve local data until confirmation.
- [x] Add configuration/actions to existing Sync settings and test round trips, wrong passwords and conditional upload behavior.

### Task 3: Provider compatibility
- [x] Keep the authorized source only in ignored `.codex-tmp`; never persist credentials in fixtures or logs.
- [x] Trace unsupported Android settings and meaningful process-routing rules. Implement Android ownership before enabling these rules; do not silently discard routing.
- [x] Record verified versus pending support accurately.

### Task 4: Delivery
- [x] Compile and run relevant Android unit tests, build debug APK and verify its signature.
- [x] Provide absolute APK path and explicitly identify unverified device/native/cloud behavior.

## Verification scope
Android unit tests: 549 passing. Native tests including confidential provider admission and fake-IP persistence: passing. Instrumentation Kotlin compiles, but was not run on a device; UI rendering remains unverified. WebDAV is explicit Android profile transfer, not iCloud/background/all-platform sync. See docs/mihomo-android-verification-20260927.md.
