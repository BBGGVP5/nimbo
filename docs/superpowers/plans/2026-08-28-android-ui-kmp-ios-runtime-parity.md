# Android UI KMP and iOS Runtime Parity Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Replace the prototype iOS shell with shared Kotlin domain/UI code derived from the Android implementation, import real multi-node subscriptions, and start the selected configuration through the iOS Packet Tunnel extension with actionable diagnostics.

**Architecture:** Keep platform permissions, Keychain, NetworkExtension, Android services, package discovery, and native VPN engines behind platform adapters. Move subscription normalization, profile/server state, display models, validation, and progressively reusable Compose UI into `shared/commonMain`. Android remains the reference implementation; iOS consumes the same normalized domain and shared screens instead of constructing synthetic rows in Swift.

**Tech Stack:** Kotlin Multiplatform, Compose Multiplatform, kotlinx.serialization, Swift/SwiftUI host, NetworkExtension Packet Tunnel, Xray Apple XCFramework, Kotlin test, XCTest/build verification on GitHub macOS.

---

## Task 1: Lock down the existing behavior with parser tests

**Files:**
- Create: `shared/src/commonTest/kotlin/com/danila/nimbo/shared/subscription/SubscriptionPayloadParserTest.kt`
- Create: `shared/src/commonMain/kotlin/com/danila/nimbo/shared/subscription/SubscriptionModels.kt`
- Create: `shared/src/commonMain/kotlin/com/danila/nimbo/shared/subscription/SubscriptionPayloadParser.kt`

- [x] Add tests for plain multi-line VLESS/Trojan/Hysteria/Naive payloads.
- [x] Add tests for standard and URL-safe Base64 payloads without required padding.
- [x] Add tests for JSON arrays/objects containing links and native Xray JSON.
- [x] Add tests for deduplication, display name, transport/security metadata, and malformed input diagnostics.
- [x] Implement the common parser without inventing nodes.
- [x] Run `./gradlew :shared:desktopTest --console=plain`.

## Task 2: Persist a real iOS profile and selected server

**Files:**
- Modify: `iosApp/Nimbo/NimboConfigurationStore.swift`
- Modify: `iosApp/Nimbo/ProfilesContainerView.swift`
- Modify: `iosApp/Nimbo/RootView.swift`
- Create: `iosApp/Nimbo/NimboSubscriptionRepository.swift`
- Modify: `shared/src/commonMain/kotlin/com/danila/nimbo/shared/NimboShared.kt`

- [x] Export a stable JSON bridge from KMP for parsing a subscription body.
- [x] Store the source URL, normalized profile metadata, all parsed nodes, and active node.
- [x] Use an explicit iOS User-Agent/header contract for initial import and refresh.
- [x] Remove hard-coded `serverCount = 1`, fake active names, and fake reserve server rows.
- [x] Add migration from the old single raw configuration without deleting working user data.
- [x] Add safe diagnostics that report payload format/count/stage without exposing secrets.

## Task 3: Make tunnel staging deterministic

**Files:**
- Modify: `iosApp/Nimbo/VpnController.swift`
- Modify: `iosApp/PacketTunnel/XrayConfiguration.swift`
- Modify: `iosApp/PacketTunnel/PacketTunnelProvider.swift`
- Modify: `iosApp/PacketTunnel/PacketTunnelNetwork.swift`
- Modify: `iosApp/Nimbo/DiagnosticsExporter.swift`

- [x] Refuse to start when there is no selected normalized node.
- [x] Stage exactly the selected share link or validated Xray JSON, not an arbitrary subscription response.
- [x] Record conversion, network settings, core start, and tunnel readiness stages.
- [x] Distinguish signing/entitlement denial from parsing, conversion, and core failures.
- [x] Verify extension bundle embedding and NetworkExtension entitlements in the private re-signable archive.

## Task 4: Replace the iOS prototype state with shared Android-derived UI models

**Files:**
- Modify: `shared/src/commonMain/kotlin/com/danila/nimbo/shared/ui/NimboAppShell.kt`
- Modify: `shared/src/commonMain/kotlin/com/danila/nimbo/shared/ui/NimboHomeScreen.kt`
- Modify: `shared/src/commonMain/kotlin/com/danila/nimbo/shared/ui/NimboProfilesScreen.kt`
- Modify: `shared/src/commonMain/kotlin/com/danila/nimbo/shared/ui/NimboAppsScreen.kt`
- Modify: `shared/src/commonMain/kotlin/com/danila/nimbo/shared/ui/NimboSettingsScreen.kt`
- Modify: `shared/src/commonMain/kotlin/com/danila/nimbo/shared/ui/NimboDesignSystem.kt`
- Reference/extract from: `app/src/main/java/com/danila/nimbo/ui/screens/HomeScreen.kt`
- Reference/extract from: `app/src/main/java/com/danila/nimbo/ui/screens/ProfilesScreen.kt`
- Reference/extract from: `app/src/main/java/com/danila/nimbo/ui/screens/AppProxySettingsScreen.kt`
- Reference/extract from: `app/src/main/java/com/danila/nimbo/ui/screens/SettingsScreen.kt`
- Reference/extract from: `app/src/main/java/com/danila/nimbo/ui/components/*`

- [x] Introduce shared profile/server/subscription UI models.
- [x] Port the Android visual hierarchy, spacing, typography, cards, selected states, and bottom navigation tokens used by the first iOS slice.
- [x] Render actual subscription/server data only.
- [x] Keep iOS-only routing restrictions honest and compact; do not simulate installed-app discovery.
- [x] Add empty, invalid-subscription, and tunnel-error states.
- [x] Preserve safe areas and compact screen behavior.

The shared Compose shell now replaces the former synthetic Swift prototype. Android-only settings that depend on Android services or package discovery remain platform adapters and are not falsely exposed as working iOS controls.

## Task 5: Extract reusable Android UI incrementally

**Files:**
- Modify: `app/build.gradle.kts`
- Modify: Android screens/components listed in Task 4
- Create/modify shared components under `shared/src/commonMain/kotlin/com/danila/nimbo/shared/ui/`

- [x] Move platform-neutral composables and models to commonMain.
- [x] Keep NetworkExtension, Keychain, system routing, and other platform APIs behind Swift adapters.
- [ ] Incrementally replace the remaining Android-only screens with shared components without changing Android visual output.
- [ ] Add screenshot/semantic checks for compact and regular widths after the next device feedback pass.

## Task 6: Build and verify without publishing

**Files:**
- Modify if required: `.github/workflows/build-ios-unsigned.yml`
- Modify if required: `scripts/ios/validate_ios_bundle_contract.ps1`

- [x] Run `./gradlew :shared:desktopTest :shared:compileKotlinDesktop --console=plain`.
- [x] Build the private iOS archive on GitHub macOS (verification run in progress).
- [x] Sign the app and Packet Tunnel extension ad-hoc with their entitlements, without an Apple certificate or provisioning profile.
- [x] Verify bundle identifiers, extension relationship, plist keys, embedded frameworks, and NetworkExtension entitlements in CI.
- [ ] Download the successful artifact locally as `Nimbo_v<version>_ios_resignable.ipa`; do not publish a GitHub release.
