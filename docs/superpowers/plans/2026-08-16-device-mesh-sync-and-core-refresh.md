# Device Mesh Sync and Core Refresh Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Let any Nimbo Android device show a short-lived QR for another phone or Nimbo Desktop, keep a trustworthy multi-device list on every paired device, sync selected compatible data in either direction, update the embedded VPN cores from verified official releases, and remove avoidable delays and false failures from Android connection startup.

**Architecture:** Extend the existing LAN-only `nimbo-cross-sync-v1` protocol without adding an account, relay, or cloud dependency. Android already owns a UDP discovery engine, AES-256-GCM framing, and an embedded TCP server; expose a rotating phone-hosted QR backed by that same one-time session, generalize desktop-specific models and copy to device-neutral names while preserving JSON compatibility, and exchange a sanitized linked-device directory so Desktop and phones converge on the same device graph. Persistent sync continues to require the per-device secret and an explicit approval on the receiving device. Core updates are accepted only after the official release, digest, archive layout, supported architectures, and runtime API are verified. Android startup treats a running core plus a usable underlying network as the fast readiness gate and leaves slow external probes as bounded diagnostics/recovery signals.

**Tech Stack:** Kotlin, Jetpack Compose, CameraX/ML Kit, Android `VpnService`, AES-256-GCM, UDP/TCP sockets, Gson, JUnit; Rust, Tokio, ring, Tauri 2, React/TypeScript; official XTLS/libXray and XTLS/Xray-core release artifacts, PowerShell, Gradle, Cargo, npm.

---

### Task 1: Lock protocol compatibility and device-neutral models

**Files:**
- Modify: `app/src/main/java/com/danila/nimbo/sync/CrossPlatformSync.kt`
- Modify: `app/src/test/java/com/danila/nimbo/sync/CrossPlatformSyncTest.kt`
- Modify: `C:/Users/Danila/Desktop/nimbo-app-main/apps/ui/src-tauri/src/cross_sync.rs`
- Modify: `C:/Users/Danila/Desktop/nimbo-app-main/apps/ui/src/lib/api.ts`

- [ ] Add tests for Android-hosted QR parsing, phone/desktop platform metadata, linked-device directory merge, expiry, deduplication by stable device id, and rejection of the local device or malformed/public endpoints.
- [ ] Introduce a device-neutral paired-device model while retaining the existing serialized field names needed by already paired Beta 5 installations.
- [ ] Add a bounded `linked_devices` bundle field containing only stable id, friendly name, platform/version, last-seen time, and capability flags; never include pairing keys, subscription URLs, logs, IP history, VPN state, or permissions.
- [ ] Merge directories monotonically by device id and freshest `last_seen_ms`, cap the list, and prevent a remote peer from overwriting the local device identity.

### Task 2: Make Android a QR pairing host

**Files:**
- Modify: `app/src/main/java/com/danila/nimbo/sync/CrossSyncDiscovery.kt`
- Modify: `app/src/main/java/com/danila/nimbo/sync/CrossSyncPairingEngine.kt`
- Modify: `app/src/main/java/com/danila/nimbo/ui/screens/CrossPlatformSyncScreen.kt`
- Modify: `app/src/main/java/com/danila/nimbo/ui/components/QrCodeDisplayBottomSheet.kt`
- Modify: `app/src/main/java/com/danila/nimbo/utils/PreferencesManager.kt`

- [ ] Give the embedded Android server an explicit one-time host session with a 256-bit random key, session id, comparison code, private LAN endpoint, and rotating expiration.
- [ ] Build the same `nimbo-sync://pair` URI used by Desktop and render it in a phone QR sheet with countdown, device name, transport, refresh, and close controls.
- [ ] Add clear actions for “Показать QR” and “Сканировать QR”, wording all flows as device-to-device rather than PC-only.
- [ ] Route scanned phone QR through the existing encrypted client/state machine, show both phone passports, preserve category selection, and require acceptance plus matching comparison code on the receiving phone.
- [ ] Persist successful Android↔Android pairings and keep manual/background sync semantics identical to Desktop pairings.

### Task 3: Propagate and manage the multi-device graph

**Files:**
- Modify: `app/src/main/java/com/danila/nimbo/sync/CrossPlatformSync.kt`
- Modify: `app/src/main/java/com/danila/nimbo/sync/CrossSyncDiscovery.kt`
- Modify: `app/src/main/java/com/danila/nimbo/ui/screens/CrossPlatformSyncScreen.kt`
- Modify: `C:/Users/Danila/Desktop/nimbo-app-main/apps/ui/src-tauri/src/cross_sync.rs`
- Modify: `C:/Users/Danila/Desktop/nimbo-app-main/apps/ui/src/pages/CrossPlatformSync.tsx`
- Modify: `C:/Users/Danila/Desktop/nimbo-app-main/apps/ui/src/styles.css`

- [ ] Include the sanitized device directory in every approved sync response and receipt, then merge it locally after authentication succeeds.
- [ ] Show all known phones and computers on Desktop with platform, Nimbo version, last seen, direct/indirect status, and whether manual sync is currently possible.
- [ ] Show the same list on Android, distinguish the current device, directly paired peers, and peers learned through another device, and do not expose a sync action for an indirect peer without its own key.
- [ ] Update pairing success and removal flows so two phones remain visible on Desktop after either phone next syncs with it, without copying secrets between devices.
- [ ] Add tests for a three-device convergence scenario and removal/re-pairing behavior.

### Task 4: Verify and refresh the Android and Desktop VPN cores

**Files:**
- Inspect/modify after verification: `app/libs/libxray.aar`
- Modify if the artifact changes: `app/build.gradle.kts`
- Inspect/modify after verification: `C:/Users/Danila/Desktop/nimbo-app-main/target/xray/**`
- Inspect/modify: `C:/Users/Danila/Desktop/nimbo-app-main/apps/installer/src-tauri/src/payload.rs`
- Inspect/modify: `C:/Users/Danila/Desktop/nimbo-app-main/apps/ui/src-tauri/src/commands.rs`

- [ ] Query only official XTLS/libXray and XTLS/Xray-core stable releases and record tags, publication dates, assets, and official digests.
- [ ] Inspect the currently embedded Android AAR and Desktop executables by actual archive contents, hashes, ABIs, and `version` output instead of trusting display strings.
- [ ] Download candidates to a temporary directory, verify official SHA-256/digest metadata, required architectures, and the Android `libXray.LibXray.invoke` API before replacement.
- [ ] Replace only older compatible artifacts, update accurate About/version metadata, and keep current binaries byte-for-byte when no newer verified stable release exists.
- [ ] Verify installer resource paths still embed the refreshed Desktop core for Windows and Linux.

### Task 5: Stabilize and shorten Android connection startup

**Files:**
- Modify: `app/src/main/java/com/danila/nimbo/vpn/MyVpnService.kt`
- Modify: `app/src/main/java/com/danila/nimbo/vpn/TunnelHealthPolicy.kt`
- Modify: `app/src/main/java/com/danila/nimbo/vpn/VpnRecoveryPolicy.kt`
- Modify: `app/src/test/java/com/danila/nimbo/vpn/TunnelHealthPolicyTest.kt`
- Modify: `app/src/test/java/com/danila/nimbo/vpn/VpnRecoveryPolicyTest.kt`

- [ ] Trace the normal connect, network handoff, probe, and recovery timelines and add regression tests for false-negative HTTPS checks, transport switches, and stale retry jobs.
- [ ] Eliminate duplicate core starts and cancel superseded connection attempts before they can stop or overwrite the winning tunnel.
- [ ] Use fast local readiness signals first, keep external HTTPS checks short and non-blocking where safe, and avoid classifying one blocked control domain as a dead VPN.
- [ ] Reset retry backoff on a genuinely new usable network, debounce flapping without waiting seconds after a stable handoff, and keep user disconnect authoritative.
- [ ] Improve logs so core failure, missing underlying network, DNS failure, blocked probe, timeout, cancellation, and recovery exhaustion are distinct.

### Task 6: Write Beta 5 user changelogs

**Files:**
- Modify: `CHANGELOG.md`
- Modify: `C:/Users/Danila/Desktop/nimbo-app-main/CHANGELOG_NIMBO.md`

- [ ] Write separate Android and Desktop sections in user language, covering only verified Beta 5 behavior.
- [ ] Highlight phone-to-phone QR sync, the shared device list, selective encrypted transfer, connection recovery improvements, updated core versions, NaiveProxy, refreshed themes/backgrounds, UI fixes, and reliable updates where present.
- [ ] Avoid internal class names, protocol implementation details, unverified promises, and duplicate bullets from earlier betas.

### Task 7: Verify both products

**Files:**
- Verify: Android unit tests and debug packaging
- Verify: Desktop Rust tests and frontend production build

- [ ] Run focused Android cross-sync, crypto, connection, and recovery tests.
- [ ] Run `gradlew.bat testDebugUnitTest assembleDebug` and inspect packaged native ABIs.
- [ ] Run focused Desktop cross-sync/core tests, then `cargo test -p nimbo-ui` and `npm --prefix apps/ui run build`.
- [ ] Report changed files, exact embedded core versions/hashes, test/build results, and any device-only checks still required.
