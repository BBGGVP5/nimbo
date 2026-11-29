# Native iOS universal-v2 redesign — implementation and verification

**Historical initial-slice report.** The user subsequently authorized a bounded scanner/native-sheet follow-up; see [the follow-up report](C:/Users/Danila/AndroidStudioProjects/Nimbo/iosApp/docs/scanner-follow-up-2026-09-19.md). The earlier freeze below was lifted only for that scope. It resolves the reported scanner queue/MainActor source risk and adds narrow large-text fixes: four follow-up production files, aggregate 93/93 source checks and 24 production files versus the original baseline. The 91/91, 22-file totals below describe the original completed slice; the live source-verification JSON has been regenerated. Neither report claims Apple compilation or device verification.

Implemented only inside `iosApp`, against the existing `docs/superpowers/plans/2026-09-19-universal-redesign.md` contract and approved `artifacts/design-preview/universal-v2` composition. Development display version remains **1.3.0-beta.1**, project build **180**. No deployment, signing, publishing or commits were performed.

## Screen inventory and source coverage

| Surface | Implemented source changes | Runtime owner / verification limit |
| --- | --- | --- |
| Active application shell | Floating 16pt-inset native navigation; Home / Profiles / Routing / Settings; `stats` still resolves; actual bottom safe-area reservation; one bridge dispatch per selection | `RootView` still hosts the same shared Compose controller. SwiftUI rendering needs a Mac/device. |
| Native navigation | iOS 26 regular glass; earlier regular material; opaque surface with Reduce Transparency, increased contrast or refraction disabled; Reduce Motion respected; selected VoiceOver trait; real haptics preference | Standard labels wrap; larger text uses two columns; accessibility text sizes use a native section menu to leave space for content in short windows. |
| Profiles/import sheet | Subscription accordion; distinct info and refresh controls; selection indicators; multiline server names; separate operation result; import card; empty state; delete confirmation | Existing importer, refresh, select/staging and removal methods retained. No demo profiles, pings or provider measurements. |
| Subscription information | Separate metadata sheet: account, usage, limit, expiry, provider description, website and support; missing-metadata state | Reads `NimboSubscriptionMetaStore.current`. Existing Swift models contain **no logo URL**, so no logo field was removed or fabricated. |
| Diagnostics | Intro/action layout; separate event categories and privacy card; actual preparation indicator; redacted failure; prepared-file state and ShareLink | Export uses existing diagnostic bundle / provider diagnostics. Prevents repeat preparation and stale file display during a new export. |
| Readiness (launch + diagnostics child) | Check cards with status text/icons; codes disclosed progressively; real busy indicator; full VPN-profile setup and quick-control instructions retained | Original `inspect()` is unchanged, including signing/profile checks. No claims of actual signature validity. |
| Sync | Entry and transfer stages separated; independent QR/manual input; verification code/peer; both actual transfer direction actions; success/failure/busy states | Existing protocol and engine unchanged, including direction wire values `desktop_to_android` / `android_to_desktop`. |
| QR import/sync | Native scrollable scanner sheet; explicit camera permission state; actionable camera errors/retry/settings; cancel; preview sized to its view and orientation; teardown stops capture | Subscription QR now reaches the existing importer, instead of being accidentally restricted to sync URLs. Sync explicitly requires a sync QR. AVFoundation needs device validation. |
| Camera permission wording | `project.yml` now states «Камера нужна для сканирования QR-кодов подписок и синхронизации устройств.» | The checked-in `Nimbo/Info.plist` has no literal `NSCameraUsageDescription`; it remains unchanged and receives the property during project generation. |
| About | Approved cloud identity; grouped application/device/network metadata; rows stack when values do not fit; User-Agent selectable | Uses actual bundle/device information. |
| Update download | Native download sheet with actual indeterminate operation, retry/error, saved-file state, ShareLink and release page | Uses existing async download service and existing Compose progress messages. Adds reentry guard; no invented percentage/timer. |
| Alternate/legacy shells | Both use the same native tab presentation and Compose route forwarding | Dormant shells; active `RootView` was not replaced. |
| Native home/settings containers | Compact real connect/disconnect fallback; button uses `Image("NimboCloud")` only when `vpn.state == .connected`, otherwise `power`; real errors; settings shortcuts reserve space rather than cover the content | Existing disconnect-on-connected/connecting action, busy indicator and preparing/disconnecting disable rules retained. Dormant fallback surfaces, not a replacement for main-owned shared Home or Settings. |
| Control Center toggle | Reads actual `NEVPNStatus`; shows the approved `NimboCloudSymbol` only at `.connected`, otherwise `power`; gallery preview is disconnected | Connecting/reasserting still count as on for the toggle so the user can switch them off. The complete `NimboToggleTunnelIntent`, including the real tunnel action and reload, remains unchanged. Control Center requires the symbol asset variant. |
| Secondary operation phrases | Reusable cancellable 4.5-second rotation for real update download, native fallback connecting/preparing and sync `.working` only | Real state/progress/errors remain primary. No rotation during sync code confirmation. Reduce Motion freezes text; disappearance/error/completion cancels work. No fake percentages or success. |
| VPN startup error handling (explicitly expanded ownership) | Distinguishes accepted start requests from observed NE startup; scopes late error callbacks to their attempt and actual connection | Fixes a source-confirmed stale-status path matching the brief-error report. Actual device reproduction remains pending. Genuine errors and the existing 30-second watchdog remain. |
| Launch and system sheets | Launch light/dark canvas updated. Existing approved cloud assets preserved. Share/document picker remain system surfaces. | App Intents shortcuts, backup bridge, assets and tunnel code unchanged. The fixed Connect shortcut already uses `power`; shortcuts do not display live VPN state. |

## Primitives and appearance

`NimboNativeDesign.swift` centralizes canvas/panel/raised/ink/secondary/border/accent plus semantic success/error colors, 18pt cards, 48pt primary/secondary actions, 16pt page spacing, section headings, notices/progress and cloud identity. Content columns cap at 680pt on larger screens. System font metrics use `ScaledMetric`; the saved app text scale supplements system Dynamic Type without limiting accessibility sizes. Native navigation retains explicitly saved accent, haptics, refraction and motion preferences. Its new default accent is E8E8E8, with 202020 in light mode. Decorative legacy style keys are not rewritten; their old blue/gradient shells do not define the new chrome.

The approved template at `Branding/Branding.xcassets/NimboCloud.imageset/cloud-template.svg` is byte-identical to `assets/branding/1.3.0-beta.1/cloud-template.svg`. It was reused, not regenerated.

## Bridge coordination

- No `shared/` files were edited. Main owns shared Compose Home, profiles, settings, advanced settings, update checking/channel settings and their states.
- Primary native wire names are `home`, `profiles`, `routing`, `settings`; `stats` remains accepted. Existing native notification handlers and functional methods remain present.
- SwiftUI reserves the actual panel size through `.safeAreaInset(edge: .bottom)`. Main reports shared padding now follows `showBottomBar`: **116 dp** with the shared bar, **16 dp** without it. Native reservation is unchanged. Verify the combined result on Apple hardware; this worker did not edit shared padding or introduce a bridge API.
- Shared default `glass` is compatible with flat body panels plus native glass navigation. Saved preferences were not reset.
- Models still have one active subscription and no provider logo URL; this slice does not invent multiple profiles or silently remove metadata.

## Verification actually run

The root directory has no `.git` repository metadata, so an explicit baseline was saved before source edits under `iosApp/build/universal-redesign/baseline`, with hashes in `baseline-sha256.json`. Unrelated implementation was preserved against that snapshot.

Commands from repository root:

```powershell
Get-Command swift,python,node,xcodebuild -ErrorAction SilentlyContinue
python -m pip install --disable-pip-version-check --target iosApp/build/universal-redesign/python-deps tree-sitter==0.26.0 tree-sitter-swift==0.7.3
python iosApp/Tools/verify-universal-redesign.py
python iosApp/Tests/test_vpn_startup_contracts.py
```

Final result including startup-policy and secondary-phrase integration: **91/91 source checks passed**, covering **22 changed production files**. The separate regression suite passed **13/13 source tests** (nine startup integration checks and four phrase checks). Machine-readable results and the exact production file inventory are in `iosApp/build/universal-redesign/source-verification.json`.

The original baseline and its hashes remain unchanged. `project.yml` has a narrow verification exception: the verifier constructs the expected file by replacing only the original camera-purpose block, then compares the entire file. Any other project change still fails this check. The checked-in `Nimbo/Info.plist` remains hash-protected; its camera-purpose literal is additionally checked for consistency if present. No version, signing, entitlement, dependency or target setting is exempted.

`ControlWidget/NimboControlWidget.swift` is now an explicitly allowed presentation/state-provider change. The verifier compares the complete VPN intent against baseline and checks actual-status fetching, disconnected preview, transitional off semantics and connected-only cloud branches. All other ControlWidget files retain hash protection. Native Home receives matching icon/action/busy source checks; these do not execute Swift or simulate a tunnel.

### Control Center branding and native sync re-verification

- The only `Image` references in the Control Center view are `NimboCloudSymbol` and the system `power`. No old keyhole/lock fallback is present. The connected branch uses the custom cloud symbol, while other actual states use power, per the connection-button requirement.
- `NimboCloudSymbol.symbolset/Contents.json` resolves the actual SVG. All **27** vector paths (nine weights, three sizes) retain exactly the approved cloud/swoosh outline from `assets/branding/1.3.0-beta.1/cloud-template.svg`.
- The `NimboControlWidget` target explicitly includes `Branding/Branding.xcassets` as resources; the application embeds that target; `NimboControlWidgetBundle` declares `NimboControlWidget()`. These are project/source declarations, not verification of a built extension bundle.
- The toggle label supplies the icon; its `NimboToggleTunnelIntent` supplies the unchanged real `setEnabled(value)` action and `reloadControls` call. The intent itself does not choose an icon. App Shortcuts remain separate fixed actions with their existing valid system glyphs.
- All seven real sync engine states have explicit native UI coverage: `idle` (QR/manual entry), `connecting` (busy), `awaitingApproval` (verification code), `chooseDirection` (both transfer choices), `working` (busy), `completed` (actual summary), and `failed` (actual reason plus entry/retry). They use the shared native light/dark cards, scaled typography and scrolling. QR capture has its own permission/error/retry/settings/close surface. No pairing data or timers were invented.
- **Device-only / Apple-toolchain checks remain:** `actool` validation of the custom symbol, compiled extension resources/metadata, actual Control Center appearance and refresh, iOS permission presentations, two-device sync exchange, VoiceOver and native screenshots. None was run on Windows; source coverage must not be reported as rendered or functional device verification.

Checks include Swift grammar against baseline, unchanged unrelated VPN/configuration/ping/subscription/metrics/update-check methods, preserved notification registrations, protected tunnel/sync/storage/backup/widget implementation hashes, cloud identity, version metadata, safe-area/accessibility branches, independent profile callbacks, QR lifecycle and real update operation. The parser reports **two inherited grammar limitations**: the existing diagnostics `try? await` expression and an existing controller `?? false` expression. They are recorded, not silently counted as successful compilation. Changed source introduces no additional parser errors.

These are **source checks**, not Swift typechecking, XCTest, Xcode builds, simulator screenshots or VPN/device verification. No new rendered iOS screenshots were produced. The inspected reference screenshot belongs to the agreed HTML preview and is not evidence of native SwiftUI rendering.

## Startup bug: evidence, targeted fix and tests

The original controller called `synchronizeStatus()` immediately after `startVPNTunnel()`, with `pendingConnection = true`. Apple documents that the start method returns immediately; a still-disconnected status is not evidence that the requested startup has already failed. The old terminal branch could therefore publish `IOS_TUNNEL_DROPPED` before the real transition. Its later `fetchLastDisconnectError` callback lacked attempt/current-status guards and could overwrite a subsequent successful connection. With no reported error, the presentation substituted `NimboSigningReport.problem`, explaining the screenshot's unsupported assertion about a missing extension signing profile. These are inspected source paths consistent with the report, **not an on-device trace or confirmed device reproduction**.

The new pure `NimboVpnStartAttempt` policy distinguishes preflight, accepted request awaiting status, observed startup and reported failure. Old terminal status waits under the existing **30-second watchdog**; synchronous start errors still fail immediately, and observed startup followed by terminal status still reports failure. The attempt begins before asynchronous configuration preparation, and token checks prevent a cancelled attempt from initiating a later start. Success, explicit disconnect, retry and recovery invalidate outdated disconnect callbacks. Callbacks also verify connection identity and current terminal status. Duplicate terminal notifications preserve genuine failures. Notifications from unrelated connection objects are ignored.

Missing disconnect errors now receive an honest unknown-cause message. Actual system/provider error descriptions remain redacted and visible. Generic permission failures no longer imply missing signing entitlements. Independent readiness/signing inspection remains unchanged; no signing validation, entitlement, tunnel provider or configuration transport was bypassed or modified.

**Scope exception:** the user explicitly extended this worker's permission to `Nimbo/VpnController.swift` startup/error logic. The original baseline remains intact. The verifier permits changes to exactly these existing methods: `connect`, `disconnect`, `synchronizeStatus`, `scheduleStatusPollIfNeeded`, `reportUnexpectedDisconnect`, `applyDisconnectError`, `errorPresentation`. Other method bodies are compared against baseline. The supporting property changes replace `pendingConnection` with the pure policy, and the initializer filters notifications by connection identity; these are reviewed source changes, not a whole-file signing/configuration exemption.

`Tests/test_vpn_startup_contracts.py` checks production source ordering, policy branches, current-attempt/current-connection guards, timeout/error preservation, unchanged independent signing inspection and phrase lifecycle integration. Its **13 tests passed on Windows**. This is structural regression coverage, **not execution of the Swift state machine**. `Tests/VpnStartAttemptTests.swift` supplies six executable scenarios for the actual pure Swift policy (stale status, observed failure, late callback after success, cancellation/retry, recovery, preflight). They parse, but **were not executed** because `swiftc` is unavailable. Run them on a Swift-equipped host using the command in that file. Capture real NE status/attempt timing on an iPhone, especially fast connect, start rejection, timeout, cancel during preference staging and retry after failure.

## Swift typecheck-risk review (no Apple compiler)

Reviewed conditional view properties, result-builder closures, custom modifiers and API deployment availability, beyond the grammar parser. Conditional multi-view properties carry `@ViewBuilder`; stored result-builder closures use Swift's supported synthesized initializer behavior; custom font modifiers initialize `ScaledMetric` with its wrapped-value initializer. Color/material branches are separated rather than forced into incompatible ternary shape-style types. Glass is guarded by iOS 26 availability. The production deployment target is iOS 16; Control Center APIs remain in the iOS 18 target/availability boundary. No concrete type mismatch was found in these reviewed constructions, but this is **not a successful typecheck**.

A remaining concrete concurrency-risk site is the scanner: its serial camera queue accesses capture state from a `UIViewController` (MainActor-isolated in current SDKs), and its metadata delegate has a nonisolated protocol boundary. Under strict Swift 6 checking these sites can produce isolation diagnostics; the project currently uses Swift 5 mode, so exact severity requires its Apple compiler settings. New NE callbacks also cross into `Task { @MainActor in ... }`; SDK Sendable annotations need compiler verification. Existing one-argument `onChange` and camera `videoOrientation` usage may produce deprecation warnings. None should be represented as verified clean by the syntax parser.

## Remaining verification and ownership

### Production freeze and shared-preview limitation

Production iOS is frozen at the user's request after this source slice. This follow-up changes only this report; no native production, signing, configuration or core-picker changes are made. Control Center cloud/target checks and startup-error regression evidence above remain the completed source-verification record, not device verification.

The native `HomeContainerView` is a dormant fallback and **diverges from the latest preview composition**; it must not be treated as visual acceptance of the active mobile Home. The active app uses main-owned shared Compose. Main reports a follow-up with a centered unboxed hero and 132dp ring, nimbo wordmark/theme/add controls, labeled subscription tools and larger chart metrics, plus default-portrait tests of the new shared screens. Those shared changes and their screenshots/tests are outside this worker's verification; preview parity remains to be assessed against the actual shared screen, not this fallback.

Before release, use Xcode 26 / Apple SDKs to compile the app and extensions with the existing project generation/build workflow and available real XCFramework dependencies. Validate native/Compose safe-area integration in portrait, landscape and short windows; 320pt and iPad widths; system light/dark; saved app text scale 0.85–1.25 and accessibility XXXL; Reduce Motion/Transparency and increased contrast. Exercise VoiceOver tab selection, system section menu, keyboard focus and sheet dismissal.

On an iPhone, validate real VPN connect/disconnect, ping and refresh independence, profile import/selection, camera granted/denied/revoked states and rotation, QR subscription versus sync, two-device synchronization, diagnostic export, readiness setup permission, update success/error/retry/share, backup pick/share and Control Center. Camera capture uses the deployment-compatible orientation API (deprecated but still supported); Apple compilation can identify SDK warnings. Network privacy permission and pairing engine behavior remain pre-existing and need real network testing.

Shared Compose screens/advanced settings, Android, desktop and website are outside this worker's write ownership. This source slice covers the inventoried native redesign; release readiness and rendered parity are **not claimed** without Apple compilation and device checks. Mihomo integration, a real Xray/AWG/Mihomo core picker and its groups remain a separate backend-contract follow-on: no fake picker or Mihomo-support claim was added here.

## Apple primary documentation consulted

- [glassEffect(_:in:)](https://developer.apple.com/documentation/swiftui/view/glasseffect(_:in:)) — iOS 26 availability and regular glass shape behavior.
- [accessibilityReduceTransparency](https://developer.apple.com/documentation/swiftui/environmentvalues/accessibilityreducetransparency) — opaque fallback requirement.
- [safeAreaInset(edge:alignment:spacing:content:)](https://developer.apple.com/documentation/swiftui/view/safeareainset(edge:alignment:spacing:content:)-4s51l) — native safe-area reservation.
- [ScaledMetric](https://developer.apple.com/documentation/swiftui/scaledmetric) — numeric scaling relative to Dynamic Type text styles.
- [AVCaptureDevice.requestAccess](https://developer.apple.com/documentation/avfoundation/avcapturedevice/requestaccess(for:completionhandler:)) — permission and main-queue UI callbacks.
- [ControlValueProvider](https://developer.apple.com/documentation/widgetkit/controlvalueprovider) — generic provider value and actual async state; the provider now returns `NEVPNStatus` rather than losing connection phase in a Boolean.

- [startVPNTunnel()](https://developer.apple.com/documentation/networkextension/nevpnconnection/startvpntunnel()) — immediate return and asynchronous status notifications.
- [fetchLastDisconnectError](https://developer.apple.com/documentation/networkextension/nevpnconnection/fetchlastdisconnecterror(completionhandler:)) — optional system/provider disconnect error, not an independent proof of signing failure.
- [SwiftUI task](https://developer.apple.com/documentation/swiftui/view/task(id:name:priority:file:line:_:)) — view-lifetime cancellation and restart on identity changes; the implementation uses the deployment-compatible `.task(id:)` call.
- [UIViewController](https://developer.apple.com/documentation/uikit/uiviewcontroller) — MainActor isolation relevant to the scanner review.

## Exact changed production files

All paths below are relative to `C:/Users/Danila/AndroidStudioProjects/Nimbo/iosApp/`:

1. `Nimbo/AboutView.swift`
2. `Nimbo/Assets.xcassets/LaunchBackground.colorset/Contents.json`
3. `Nimbo/DiagnosticsView.swift`
4. `Nimbo/HomeContainerView.swift`
5. `Nimbo/LegacyComposeShell.swift`
6. `Nimbo/LiquidGlassTabShell.swift`
7. `Nimbo/NimboNativeDesign.swift` (new)
8. `Nimbo/NimboProfileInfoView.swift` (new)
9. `Nimbo/NimboQrScannerView.swift` (new, extracted from sync view)
10. `Nimbo/NimboSyncView.swift`
11. `Nimbo/NimboTab.swift`
12. `Nimbo/NimboTabBar.swift`
13. `Nimbo/NimboUpdateDownloadView.swift` (new)
14. `Nimbo/ProfilesContainerView.swift`
15. `Nimbo/ReadinessView.swift`
16. `Nimbo/RootView.swift`
17. `Nimbo/SettingsContainerView.swift`
18. `project.yml` (only `NSCameraUsageDescription` wording)
19. `ControlWidget/NimboControlWidget.swift` (connected-only cloud and actual status provider; VPN intent unchanged)

20. `Nimbo/NimboVpnStartAttempt.swift` (new pure startup policy)
21. `Nimbo/VpnController.swift` (explicitly authorized startup/error scope)
22. `Nimbo/NimboOperationPhrase.swift` (new secondary text primitive)

Support files added: `Tools/verify-universal-redesign.py`, `Tests/test_vpn_startup_contracts.py`, `Tests/VpnStartAttemptTests.swift` and this report, `docs/universal-redesign-2026-09-19.md`. Generated evidence, pre-edit backups, local parser dependencies and edit scripts are confined to `build/universal-redesign/`; `artifact-inventory.json` lists every generated file with its hash. No production file outside the listed native scope was changed by this worker.
