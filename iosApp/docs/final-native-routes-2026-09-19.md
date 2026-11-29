# Final reachable native UI inventory and build handoff

## Status / boundaries

**Native visual slice complete as source and frozen for integration. Not a completed app build or release gate.** Main owns shared Home, Pauli shared settings. The subsequent explicit requirement for real Mihomo support remains **before final builds**: Pascal/main own the adapter and `iosApp/GoBridge`; iOS repository/importer/core-choice/groups/full-config wiring awaits the actual API contract. No fake picker or Mihomo support was added here. No further slice started.

Before edits, **106 non-build iosApp files** were copied and hashed under `C:/Users/Danila/AndroidStudioProjects/Nimbo/iosApp/build/final-native-routes-2026-09-19/baseline/`. All prior baselines remain unchanged. This slice changes four production files only; no packet tunnel, core, GoBridge, VPN policy, scanner policy, signing, project settings, version or shared source changes. No deploy, signing, push, upload, workflow dispatch, remote build or remote command was performed.

## Reachability, not a directory-only inventory

Entry: `NimboApp` creates `RootView`, injects `VpnController`, then prepares real configuration. `RootView.screen` creates `ComposeScreen(tab: .home)` and reserves native bottom navigation via `safeAreaInset`. `ComposeScreen` creates the existing Kotlin `NimboComposeViewController`; its shared bottom bar is disabled. Native tab selection forwards once to `NimboSetIosScreen`.

The read-only Kotlin host defines/posts **28 action constants**, exactly matching all **28 Swift notification definitions and handlers**. Tests compare sets and retain handler order against baseline. Shared route changes first update Kotlin `iosScreen`; Root updates its selected native tab only for recognized `NimboTab` values. Primary native choices are home/profiles/routing/settings; stats is still addressable. Internal shared subroutes (modules, routing profiles, notifications) remain rendered by Compose, not invented native sheets.

Source roots:
- `C:/Users/Danila/AndroidStudioProjects/Nimbo/iosApp/Nimbo/NimboApp.swift`
- `C:/Users/Danila/AndroidStudioProjects/Nimbo/iosApp/Nimbo/RootView.swift`
- `C:/Users/Danila/AndroidStudioProjects/Nimbo/iosApp/Nimbo/ComposeScreen.swift`
- Read-only `C:/Users/Danila/AndroidStudioProjects/Nimbo/shared/src/iosMain/kotlin/com/danila/nimbo/shared/ui/IosComposeController.kt`

### All notification routes

Every wire below has prefix `com.nimbo.action.`; machine-readable equivalents are in the evidence `reachable-routes.json`.

| Wire suffix(es) | Reachable result / real action | Visual owner |
| --- | --- | --- |
| `open-screen` | Shared screen switch; recognized native tab selection updated | Shared + native navigation |
| `add-profile`, `profile-settings` | `showProfiles` → ProfilesContainerView; dismissal resyncs Compose | Native import/subscription sheet |
| `diagnostics` | DiagnosticsView → ReadinessView child; real export → ShareLink | Native + system share |
| `about` | AboutView | Native |
| `open-sync` | NimboSyncView; dismissal resyncs Compose | Native seven-stage sync |
| `scan-qr` | Subscription scanner; raw result calls actual importSubscription | Native camera sheet |
| `import-file` | SwiftUI fileImporter → actual importFile | System file picker |
| `import-backup` | NimboDocumentPicker → restoreBackup | System JSON picker; real completion/error notification |
| `export-backup` | Actual export → NimboShareSheet; nil export now produces error | System share; shared notification |
| `export-module` | Actual exported file → NimboShareSheet | System share |
| `download-update` | Actual download → NimboUpdateDownloadView; retry/error/file/share | Native + system share |
| `check-update` | Actual check; real results published through existing bridge | Shared status, no extra native sheet |
| `open-update`, `open-url` | Existing external-link handler | System browser/external URL |
| `system-settings`, `save-app-rule` | Existing system-settings opener | System Settings |
| `toggle-vpn`, `connect-fastest` | Existing controller/ping selection; actual state published | Shared Home; policy unchanged |
| `refresh-profile`, `select-server` | Actual repository/staging callbacks | Shared state; native sheet has independent existing actions |
| `ping-server`, `ping-all` | Actual ping services | Shared metrics |
| `import-subscription`, `import-clipboard` | Existing importer; actual results/status | Shared notification/profile state |
| `copy-text` | Clipboard write + existing notification | Shared notification |
| `routing` | Existing restageConfiguration | Shared routing UI |
| `appearance-changed` | Existing appearance/nav state update | Shared + native appearance |

### Native presentations and nested states

Root has **nine sheet bindings**, plus fileImporter: readiness (first launch per build), QR, profiles, diagnostics, about, sync, backup/module share URL, update download, backup picker. Each is accounted for above. Readiness is also reachable from diagnostics. Profiles has a separate information sheet and destructive confirmation. Sync has its own scanner restricted to the unchanged sync prefix. Diagnostics and completed downloads use system ShareLink. Native cards/notice text cover true busy/error/empty/completion states; no demo timers, profiles or progress percentages.

All custom native sheets use the scrollable NimboPage, scaled typography and flat monochrome body panels. System pickers/share/permission dialogs remain system-owned rather than being re-skinned. Glass/material usage in Nimbo source is confined to **NimboTabBar**: iOS 26 availability guard, earlier regular material, opaque fallback for Reduce Transparency/increased contrast/refraction off. Body panels are not glass. Native actions preserve Reduce Motion/haptic preferences and real callbacks.

Control Center is an independent extension route, not a Root sheet: its approved connected-only `NimboCloudSymbol`, asset/target inclusion and complete real VPN intent remain unchanged and checked. App Intents are also separate real system actions, not native app pages.

**Excluded dormant surfaces:** HomeContainerView, SettingsContainerView, LegacyComposeShell and LiquidGlassTabShell are not instantiated by the active Root/Compose host path. They were neither deleted nor rebuilt for inventory credit. Native fallback Home still differs from the current shared 118/132 centered unboxed hero. Shared Home/settings/advanced editor parity is main/Pauli-owned, not verified by this native source inventory.

## Actual production improvements and exact paths

1. `C:/Users/Danila/AndroidStudioProjects/Nimbo/iosApp/Nimbo/ProfilesContainerView.swift`: removed legacy icon-only information/delete controls from the reachable profile sheet. Information and refresh are labeled independent buttons, arranged using AnyLayout horizontally or vertically at XXXL/accessibility/app text scale >1.15. Full-width labeled destructive action retains confirmation and disabled state; the accordion title no longer competes with a fixed info icon. Import/select/refresh/remove method bodies are unchanged.
2. `C:/Users/Danila/AndroidStudioProjects/Nimbo/iosApp/Nimbo/NimboTabBar.swift`: compact vertical size class now uses the same single-row native section menu as accessibility sizes, rather than consuming short landscape content with a two-row bar. Selection, bridge forwarding, haptics, glass and opaque fallbacks are unchanged.
3. `C:/Users/Danila/AndroidStudioProjects/Nimbo/iosApp/Nimbo/NimboQrScannerView.swift`: camera preview is 160pt in compact-height contexts, 280pt otherwise, leaving more scrollable room for instructions/errors/retry. The entire representable/controller suffix, request policy, capture owner and QR payload rules remain unchanged against this baseline.
4. `C:/Users/Danila/AndroidStudioProjects/Nimbo/iosApp/Nimbo/RootView.swift`: launch-readiness close action gets an explicit minimum 44×44 hit target. A failed backup export now reports failure; actual backup restore completion/failure now uses the existing notification channel instead of only logging errors. Restore/storage/ping operations are unchanged; success is sent after completion, errors are redacted. No new native modal or invented progress was added.

There were no remaining reachable custom blue/gradient/legacy-glass body surfaces in the inspected native source. This is a source conclusion, not rendered proof. Compact size class is an adaptive signal, not a guarantee that every short iPad window is classified compact; those windows remain in device QA.

## Verification and exact supporting changes

- **11/11 final-route source tests passed** (initial layout test run was red with four expected failures).
- **11/11 scanner source tests passed**; **13/13 VPN/phrase source tests passed**.
- **93/93 general redesign source checks passed**, two inherited parser limitations, no new syntax errors. Aggregate original-baseline production inventory remains 24 files; the four current files were already part of that inventory.
- Every new/changed native presentation construction was reviewed for source type-risk: AnyLayout branches have the same erased type; HStackLayout/VStackLayout and verticalSizeClass are deployment-compatible; no new conditional opaque-return mismatch. This is not Swift typechecking.
- No `swift`, `swiftc`, Xcode or iPhone runtime here. Portable Swift scenarios from prior slices remain unexecuted. No simulator/device screenshots, Thread Sanitizer or real VPN/camera/Control Center execution is claimed.

Supporting changes:
- New `C:/Users/Danila/AndroidStudioProjects/Nimbo/iosApp/Tests/test_final_native_routes.py`.
- Updated `C:/Users/Danila/AndroidStudioProjects/Nimbo/iosApp/Tests/test_scanner_follow_up.py`: explicitly names this later slice's three additional presentation files rather than resetting its baseline. The final-route suite independently protects all production files and proves unchanged scanner controller and functional method bodies.
- Updated `C:/Users/Danila/AndroidStudioProjects/Nimbo/iosApp/Tools/verify-universal-redesign.py`: strips only the two exact new backup notification lines when comparing restoreBackup with the original baseline; no broad restore/storage exemption.
- New `C:/Users/Danila/AndroidStudioProjects/Nimbo/iosApp/docs/superpowers/plans/2026-09-19-final-native-routes.md` and this report.

Evidence: `C:/Users/Danila/AndroidStudioProjects/Nimbo/iosApp/build/final-native-routes-2026-09-19/` contains baseline hashes, route inventory, tests, syntax results, local feasibility metadata, cached IPA inventory, exact changed-file hashes/diff and artifact inventory. Commands: `python iosApp/Tests/test_final_native_routes.py`, `python iosApp/Tests/test_scanner_follow_up.py`, `python iosApp/Tests/test_vpn_startup_contracts.py`, `python iosApp/Tools/verify-universal-redesign.py` from repository root.

## Read-only fresh IPA feasibility (not dispatched)

Inspected local files only for build feasibility:
- `C:/Users/Danila/AndroidStudioProjects/Nimbo/.github/workflows/build-ios-unsigned.yml`
- `C:/Users/Danila/AndroidStudioProjects/Nimbo/scripts/ci/build-unsigned-ios.sh`
- `C:/Users/Danila/AndroidStudioProjects/Nimbo/scripts/ci/prepare-libxray-apple.sh`
- `C:/Users/Danila/AndroidStudioProjects/Nimbo/scripts/ci/build-libxray-awg-apple.sh`

**Existing route:** workflow declares macos-26, Java 17, pinned Go 1.27.1, XcodeGen, ldid-procursus, validation commands and the actual release build script. The script rebuilds Kotlin/Native shared framework and combined Xray/AWG native library, generates the Xcode project, compiles device app/PacketTunnel/Control Center, checks bundle/resources, packages an IPA with checksum/manifest. It currently describes the existing Xray/AWG path, **not an integrated Mihomo build**; main/Pascal must update/validate that contract before final builds. Availability of the configured hosted runner/toolchain pins was not queried remotely.

**Important:** despite the workflow filename, packaging is **ad-hoc/ldid re-signable**, not a byte-for-byte unsigned installable App Store build. It invokes codesign for embedded frameworks/libraries and ldid for executable entitlement blobs. No Apple certificate/profile is used by that path; ordinary installation still requires appropriate signing/entitlements. Running this path therefore also needs main's confirmation of the intended packaging/signing behavior.

There is **no release-publishing step** in this workflow. It does upload a GitHub Actions artifact with a **one-day retention**; repository access controls govern visibility, not the word “private” in its name. It triggers on manual dispatch **and push to `codex/ios-unsigned-build`**, so that push must not be used casually. No dispatch/push/upload occurred here. The current workspace has no `.git` metadata; a workflow checkout would not automatically include this local working tree.

**Local capabilities:** xcodebuild/swift/swiftc/xcodegen were not found. The checked paths for LibXray.xcframework, NimboShared.xcframework, DerivedData and generated Nimbo.xcodeproj are absent. The local SSH config is empty. Local Codex configuration names two managed SSH connections, NebulaGuard and Neivpn, with no verified Apple OS/toolchain evidence. No connection was attempted, and these must not be represented as available Mac build hosts.

**Cached artifacts:** read app Info.plist directly from all 12 `.ipa` archives under `C:/Users/Danila/AndroidStudioProjects/Nimbo/artifacts/ios/`, without extracting/modifying them. All are 1.2.0 beta artifacts; newest observed build is **160 / 1.2.0-beta.5** (local mtime September 7). No current 1.3.0-beta.1/180 archive was found in this checked cache. These are historical artifacts, not evidence of today's UI or adapter; renaming/repackaging them cannot produce a fresh build. No remote artifact availability was queried.

### Real next path, only after main confirmation

1. Finish actual Mihomo adapter and iOS config/group/repository contract; integrate main/Pauli changes and freeze the **complete** source snapshot. Keep 1.3.0-beta.1/180 unless the user changes it. Record source identity/checksums; do not build an older checkout under the new name.
2. Main chooses/authorizes either a real accessible Mac with Xcode 26 and required tools, or the configured GitHub runner **plus explicit permission for source transfer/checkout and temporary artifact upload**. Confirm runner/Go availability rather than assuming local YAML proves it.
3. On that authorized Apple host, run actual Swift policy tests, SDK compilation and the workflow's dependency/FFI checks. Then invoke the existing build route with `NIMBO_WITH_CONTROL_WIDGET=1`, `NIMBO_VERSION=1.3.0-beta.1`, `NIMBO_BUILD_NUMBER=180`, after incorporating the real adapter build path. This step is a proposal, not an executed command.
4. Retrieve the new IPA/checksum/build manifest promptly if using one-day Actions retention; verify embedded extension/assets, exact version/build, camera wording, cloud symbol and entitlements. Do not create a GitHub release or publish assets. Run iPhone install/connect/camera/sync and layout smoke checks before declaring runtime readiness.

**Handoff gate:** native visuals are frozen at this source-tested slice. Whole-app final IPA is still pending real Mihomo integration, main's build/transfer authorization, Apple compilation and device verification. No source-only result is labeled an iOS build.

## Apple references for the new layout paths

- [AnyLayout](https://developer.apple.com/documentation/swiftui/anylayout/) — changes between horizontal and vertical layout without replacing subview identity.
- [verticalSizeClass](https://developer.apple.com/documentation/swiftui/environmentvalues/verticalsizeclass) — adapts to available vertical space and device orientation; tested here only as a source branch.
