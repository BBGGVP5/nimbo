# Android Mihomo Activation Implementation Plan

> **For agentic workers:** Use task-by-task execution with disjoint native, VPN-service and UI write sets; review their integration before packaging.

**Goal:** Ship an Android test APK that can import a supported original Mihomo YAML profile, select it, establish a real protected TUN, control its groups and stop/recover without using Xray for the YAML.

**Architecture:** Keep the existing single-runtime LibXray/Mihomo AAR. Store original YAML in existing SubscriptionProfile.rawConfig with configType=mihomo and one native-profile Server marker (protocol=mihomo, profileUrl points at the document). Groups are native groups, not converted Xray servers. Preserve active-session generation and reject unsupported documents/settings before replacing a working VPN.

**Tech Stack:** Kotlin/Compose, existing Gson profile persistence, Android VpnService, pinned Mihomo Go bridge/gVisor, Gradle JVM tests and staged gomobile build.

## Task 1 — Read-only native mobile preflight
- [x] Add `preflightAndroid` operation in tools/native/mihomo-core/runtime.go, validating strict/mobile policy without native global mutations, network or listeners. Return sourceSHA256 and explicit scope; do not call it external connectivity validation.
- [x] Add Go tests for valid/invalid mobile documents and preflight while another runtime is active. Keep all prior protection/lifecycle restrictions.
- [x] Freeze native source, rebuild with scripts/ci/build-libxray-mihomo-android.ps1 and verify all ABIs/public API/core pins before changing app/libs/libxray.aar. Save the previous AAR by hash.

## Task 2 — Android API and document storage (parent)
- [x] Create app/src/main/java/com/danila/nimbo/mihomo/MihomoBridge.kt: versioned UUID request envelope, strict response ID/API/success checks, native plan availability, inspect/preflight/snapshot/select/refresh/delay helpers; never log YAML/secrets.
- [x] Create MihomoProfiles.kt in that package: original YAML bounded at 4 MiB, serialize import/replace existing profile updates through PreferencesManager, native profile marker, load by profileUrl and source hash, preserve existing profile metadata. Use existing backup serialization rather than a second unbacked store.
- [x] Add JVM tests for envelope validation, exact-source persistence projection, invalid identities/oversized input and native error sanitization.

## Task 3 — Real VPN lifecycle (VPN worker)
- [x] Add vpn/MihomoManager.kt and integrate MyVpnService, VpnCorePolicy, VpnInterfaceBuilder. Contract: MihomoBridge.call(operation, yaml?, generation?, fields?) returns Gson JsonObject envelope data, throwing safe MihomoException; MihomoProfiles.source(context, server) returns original YAML; MihomoBridge.preflight(yaml) does policy-only admission.
- [x] Establish exact native plan (172.19.0.1/30, DNS172.19.0.2, MTU1500, nonblocking, IPv6 blocked), retain protector, stop before closing original FD, serialize teardown and cancellation. Apply existing per-app coverage deliberately.
- [x] Preflight unsupported options before live-tunnel teardown. Snapshot requested core at session start; manual selection/recovery/tile use the same admission. Poll native readiness rather than Xray for Mihomo; do not run Xray ping probes against native profiles or rotate them into Xray nodes.
- [x] Add testable pure lifecycle/admission tests. Native status must not be represented as verified external reachability. No host proxy/VPN or phone operations.

## Task 4 — User-facing import, selection and groups (UI worker)
- [x] Add ui/screens/MihomoProfilesScreen.kt reachable from NimboCoreSettings.kt. Import YAML file/paste, list original profiles, select without unsolicited connect, inspect declared groups offline and control native groups/providers only for the matching active source/generation. Show clear errors and beta constraints.
- [x] Enable Mihomo only when compiled Android bridge is present. Active engine label reflects connected server protocol. Existing Auto chooses core by profile type, not by a made-up transport conversion.
- [x] Keep destructive removal confirmed and reject edits/deletion of the active profile. Nested buttons must not expand/collapse unrelated profiles. Existing subscription list shows the selected native profile marker.

## Task 5 — Verification and deliverable
- [x] Run Go suites and shared/JVM tests; compile instrumentation without running it.
- [x] Run `:app:testDebugUnitTest :shared:desktopTest :app:compileDebugAndroidTestKotlin :app:assembleDebug --console=plain` using Android Studio JBR.
- [x] Verify APK signature, identity, included native bridge and hashes; provide a clearly marked test APK. User requested no install: do not use the connected phone.
- [x] Record tested vs untested boundaries. Device connectivity, iOS integration, rule-mode/Reality/XHTTP/QUIC are not covered by this constrained Android adapter; never silently remove fields or claim full Mihomo compatibility.

No commits/publishing, no unrelated redesign changes, no installation or system network changes. Source snapshots have no Git metadata; keep before-edit copies for overlapping production files.

## Delivered verification — 2026-09-24

515 Android JVM + 113 shared tests passed; instrumentation compiled only. Final APK, signature check, native hash comparison and explicit compatibility limits: artifacts/mihomo-android-2026-09-24/README.md and verification.json. No installation or device VPN tests. This checklist covers the constrained adapter only, not the user's broader full-Mihomo/iOS request.
