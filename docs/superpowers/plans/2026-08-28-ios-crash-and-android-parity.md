# Nimbo iOS Crash Fix and Android-Parity Implementation Plan

> **For Codex:** Execute this plan in order and verify every checkpoint before producing a new unsigned IPA.

**Goal:** Stop the iOS crashes seen on Settings and Apps, replace the prototype iOS shell with the shared Nimbo interface, and make tunnel failures diagnosable on TrollStore and re-signed installations.

**Architecture:** The visible four-tab application shell lives in `shared` Compose Multiplatform code and uses the same Nimbo visual language on Android and iOS. Swift remains the platform bridge for NetworkExtension, diagnostics, device metadata, file/QR pickers, and system limitations. Generated Xcode settings and checked-in plist/entitlement sources are validated together so CI cannot silently rebuild a broken IPA.

**Tech Stack:** Kotlin Multiplatform, Compose Multiplatform, SwiftUI/UIKit bridge, NetworkExtension, XcodeGen, Gradle, XCTest/Kotlin tests.

---

## Task 1: Lock down the Compose iOS plist contract

**Files:**
- Modify: `iosApp/Nimbo/Info.plist`
- Modify: `iosApp/project.yml`
- Create: `scripts/ios/validate_ios_bundle_contract.ps1`

1. Add a validator that fails when the checked-in plist or XcodeGen properties omit `CADisableMinimumFrameDurationOnPhone = true`.
2. Run the validator and confirm it fails on the current sources.
3. Add the required key to both plist sources.
4. Run the validator and confirm it succeeds.

## Task 2: Replace the temporary shared placeholder with the real four-tab shell

**Files:**
- Modify: `shared/src/commonMain/kotlin/com/danila/nimbo/shared/ui/NimboSharedScreen.kt`
- Modify: `shared/src/commonMain/kotlin/com/danila/nimbo/shared/ui/NimboScreen.kt`
- Create: `shared/src/commonMain/kotlin/com/danila/nimbo/shared/ui/NimboAppShell.kt`
- Create: `shared/src/commonMain/kotlin/com/danila/nimbo/shared/ui/NimboDesignSystem.kt`
- Create: `shared/src/commonMain/kotlin/com/danila/nimbo/shared/ui/NimboHomeScreen.kt`
- Create: `shared/src/commonMain/kotlin/com/danila/nimbo/shared/ui/NimboProfilesScreen.kt`
- Create: `shared/src/commonMain/kotlin/com/danila/nimbo/shared/ui/NimboAppsScreen.kt`
- Create: `shared/src/commonMain/kotlin/com/danila/nimbo/shared/ui/NimboSettingsScreen.kt`
- Test: `shared/src/commonTest/kotlin/com/danila/nimbo/shared/ui/NimboNavigationTest.kt`

1. Add navigation/state tests for the four primary tabs and stable Russian labels.
2. Implement Nimbo Glass surfaces, responsive bottom navigation, cards, typography, and state colors in common code.
3. Port the Android home, profiles, apps/routing, and settings information hierarchy without Android-only APIs.
4. Keep iOS-specific limitations explicit: iOS cannot enumerate installed applications; bundle-ID routing rules remain available through import/manual entry.
5. Run common and iOS simulator tests.

## Task 3: Make the shared shell the single iOS root

**Files:**
- Modify: `iosApp/Nimbo/RootView.swift`
- Modify: `iosApp/Nimbo/ComposeScreen.swift`
- Modify: `shared/src/iosMain/kotlin/com/danila/nimbo/shared/ui/IosComposeController.kt`
- Modify: `iosApp/Nimbo/NimboApp.swift`

1. Remove the OS-version split that shows unrelated native prototypes.
2. Host the shared Compose shell for all supported iOS versions.
3. Preserve platform callbacks for VPN start/stop, diagnostics export, importing profiles, and system settings.
4. Verify tab navigation does not recreate the Compose controller or show a second completion screen.

## Task 4: Diagnose and harden Packet Tunnel startup

**Files:**
- Modify: `iosApp/Nimbo/VpnController.swift`
- Modify: `iosApp/Nimbo/DiagnosticsStore.swift`
- Modify: `iosApp/PacketTunnel/PacketTunnelProvider.swift`
- Modify: `iosApp/Nimbo/Nimbo.entitlements`
- Modify: `iosApp/PacketTunnel/PacketTunnel.entitlements`
- Test: `iosApp/NimboTests/VpnErrorMappingTests.swift`

1. Map NetworkExtension permission/configuration errors to stable diagnostic codes with bundle IDs, provider ID, signing mode, and OS version.
2. Validate the containing app and extension entitlement declarations and provider bundle identifier before saving the VPN configuration.
3. Keep secrets and subscription URLs redacted from exported logs.
4. Explain when the installed signature lacks the Network Extension entitlement instead of returning only `permission denied`.

## Task 5: Build and validate a re-signable unsigned IPA

**Files:**
- Modify: `.github/workflows/ios-unsigned-ipa.yml`
- Modify: `scripts/ios/package_unsigned_ipa.sh`
- Create: `scripts/ios/validate_unsigned_ipa.ps1`

1. Build the shared XCFramework and iOS archive in CI.
2. Package `Nimbo_v1.2.0-beta.1_ios_unsigned.ipa` without embedded provisioning or a hard-coded Team ID.
3. Validate app/extension architectures, bundle IDs, versions, plist keys, embedded Xray resources, and declared entitlements.
4. Download the IPA locally only; do not publish it to GitHub Releases.
5. Hand off the IPA plus a short TrollStore/re-signing test checklist and collect the new diagnostics if Packet Tunnel authorization is still denied.
