# Native Android universal-v2 redesign

Scope: `app/` only. Version remains `1.3.0-beta.1`, versionCode `18`. No commits, publishing, deployment, signing, shared source edits, or replacement of user-imported icons.

## Screen and factory inventory

The live entry point is `MainActivity -> MainScreen -> NimboMiniApp`, not the retained legacy `NavGraph`.

| Surface | Source coverage |
| --- | --- |
| Home: disconnected, connecting, connected, recovery, no subscription | Reordered composition; real VPN callbacks; 118dp explicit connection control within 132dp ring; selected server row; compact control preference retained; new cloud; real connected-only telemetry |
| Home subscription | Header expansion, independent info/ping/refresh; compact quota and expiry; provider description only in info; short server preview links to complete list |
| Profiles, search, server list | Lazy loading retained; search expands matching subscriptions; distinct expansion/info/action targets; independent inline ping and favorite; rename/hide/delete/reorder callbacks retained |
| Apps | Existing real app selection, VPN-only, bypass and filters retained; common neutral theme and navigation clearance |
| Settings hub | Readable tool rows replace dense action grid; labelled section chooser replaces icon-only strip; all sections retained |
| General, appearance, subscription, server, ping, advanced, backup, updates, about sections | Shared flat panels, switches, rows, dialog/control roles; current real settings state and persistence retained |
| TLS, DNS, MTU, SOCKS, routing, modules, active connections, firewall, network tools and diagnostic history | Reachable existing controls preserved; shared neutral primitives/theme inherited; no backend or policy edits |
| Sync: discovery/transport/categories, camera QR/manual QR payload, verification, transfer direction, confirmation, success/error, paired device settings | Opaque 18dp panels; full-width 48dp QR/transport controls; steady verification code; real discovery indicator; scrolling device sheet; busy sync action; engine callbacks unchanged |
| Notification history, logs, identification, language, custom/imported icons | Existing actions preserved; shared palette and available primitives inherited |
| Update details/download/pause/resume/error/ready/history/post-update | Neutral shell, readable accent button text, flat progress backdrop; existing UpdateManager flows retained |
| Connection error, QR export, delete/confirm/import/rename/provider settings | Neutral common dialog/control roles; contrast fixes; provider description separated; Android framework menus retain focus/back/Escape behavior |
| Retained legacy HomeScreen/NavGraph and widget editor | Receive shared theme/card/dialog tokens. Not the active application shell; not independently redesigned or rendered in this slice |

The floating navigation height is measured, including system inset and scaled labels, and supplied to the four root screens plus sync. Content caps at 840dp, navigation at 520dp. New profiles are collapsed independently of historical saved expansion choices.

Mobile reference-composition corrections are documented in **MOBILE-PARITY-REVIEW.md**, including concrete old deviations and remaining differences. A shared Compose image is never labelled a native Android screenshot. Final native parity build evidence is separate from the earlier successful functional-redesign build.

Core primitives added in `UniversalPrimitives.kt`: `NimboPanel`, `NimboAction`, `NimboConnectionControl`, `NimboSubscriptionHeader`, `NimboServerRow`; token roles in `UniversalTheme.kt`. Existing primitive APIs remain callable to avoid changing feature callbacks.

## Data and preference preservation

- VPN connect/disconnect/permission/deep-link methods were compared against the captured baseline and are unchanged (except removal of legacy appearance-reset migrations in `ensureNimboDefaults`).
- Palette indices are not renumbered. The absent-key default is index 8 with neutral dark/light accent. Existing saved accent, mode, icon choice and imported icon files are not rewritten.
- Absent background-style keys use no decorative background. Saved explicit decorative/background choices remain stored and selectable. Flat body surfaces replace old glass shells.
- Charts consume `VpnManager` traffic and measured app heap/native memory. No demo data, preview timers, or fake servers were imported. Empty chart histories are no longer padded with invented samples.
- Native controls keep the platform's Material focus/keyboard semantics and system animation support. The body is opaque, including dialogs. Android floating navigation uses an opaque accessible panel.

## Latest requested additions

- Connection artwork: `NimboConnectionControl` owns both round and compact variants. The cloud is shown only for established Connected with neither transition flag. Connecting retains cancellation and visible progress; disconnecting uses power/progress and is disabled against repeat input. Existing native state enum has no separate DISCONNECTING value; current adapters map its three actual values without inventing backend state. Both retained legacy real connect buttons use the same artwork selector. Clicking the cloud invokes the unchanged connection callback (disconnect).
- Quick Settings and notification small icons explicitly reference `R.drawable.nimbo_cloud`. The existing manifest QS resource and old notification alias already contain the identical single white cloud path. Tile updates now also assign the glyph on supported Android 7/8, not just 10+. No launcher/custom icon data or assets changed; provider/custom large notification icons are preserved.
- `NimboOperationPhrase` provides RU/EN connection/download/update/sync secondary copy. It rotates every 4.5 seconds only while mounted and lifecycle STARTED; no animated transition. Disabled background motion or system animator disable leaves a static phrase. Completion/error removes it, paused/background operation stops its coroutine. Decorative phrases are excluded from accessibility semantics; actual status/progress/error remains visible and accessible. No invented timer/progress or backend stage was added.
- Sync manual input uses the same existing QR-payload parser/engine as the camera; it does not treat the comparison code as a credential. Pairing, approval, category save, transfer, import, unpair and sync callbacks were source-compared against baseline. Scanner camera/permissions/decoder logic was source-compared unchanged. Transport and action rows stack for narrow/large-font layouts; no decorative radar/signal traffic remains in the active composition.
- Mihomo/core picker/backend integration is intentionally **not implemented or claimed**. Dedicated follow-on owner handles it. No iOS files were edited (Android-only ownership).

## Verification

Initial Gradle run stopped in main-owned `shared/NimboSettingsScreen.kt` (callback Boolean vs Unit); shared owner subsequently fixed it. Second pass caught an Android edit-boundary/import error; corrected before verification. All original MainActivity service methods were verified against baseline.

Full command (signing deliberately disabled for both build types):

```powershell
$env:JAVA_HOME='C:/Program Files/Android/Android Studio/jbr'
./gradlew.bat --init-script app/docs/universal-redesign/unsigned.init.gradle :app:testDebugUnitTest :app:assembleDebug :app:assembleRelease :app:compileDebugAndroidTestKotlin --console=plain
```

Earlier full verification: 446 tests / 84 suites, zero failures/errors/skips, unsigned debug/release and instrumentation compile PASS (`gradle-verified.log`). Latest cloud/sync/phrase rerun is recorded separately below. The initial latest run found a nullable sanitizer-result mismatch; the safe localized fallback was corrected before rerun.

Added eight instrumentation contracts (compiled, not device-executed): round/compact cloud and cancellation/disconnect transitions; sync category disabled/single-dispatch behavior; secondary phrase removal while actual status remains; plus info/ping/refresh cannot toggle subscription expansion; ping/favorite cannot select a server; a busy refresh cannot submit duplicate work. The extra mobile UI contract checks separate 96dp plots and actual passed memory values; the connection contract also checks 132/118 geometry. Five added JVM tests cover default dark/light tokens, readable button labels including saved custom accents, all eight connected/transition flag combinations, and localized phrase/4.5-second/no-fake-numeric-progress contracts. `check-cloud-sync.py` validates the exact monochrome cloud vectors, icon-only notification changes, unchanged QR and sync dispatch, and 80 protected sync/launcher files against baseline. `check-preservation.py` validates original VPN/permission/deep-link methods.

## Device-only and remaining verification

No connected Android device was available (`adb devices` returned no devices). No signed test APK was produced per instruction, so instrumentation tests are compiled, not executed, and no new native rendered screenshots are claimed. The provided universal-v2 Android image was visually inspected as the composition reference; it is not evidence of the native result.

Real VPN establishment/recovery, notification permission UX, network ping/refresh concurrency, imported-icon launcher appearance, actual update installation/resume, accessibility services, keyboard focus traversal, and physical edge-to-edge/large-font rendering need a device pass. Nested advanced layouts inherit the new primitives but have not each been visually rendered; this report does not claim a complete visual audit of every retained native route.

## Exact changed files

`changed-files.json` records each new/modified source/test file with SHA-256, compared to `baseline-hashes.json`. `android.patch` records the diff for existing source files; the new source/test files are listed separately in the JSON. `baseline/` preserves original files because this checkout has no Git metadata. Build outputs and these evidence files are additional generated artifacts under `app/`.

### Source/test inventory (31 files)

- `C:/Users/Danila/AndroidStudioProjects/Nimbo/app/src/androidTest/java/com/danila/nimbo/ui/components/UniversalInteractionTest.kt` — new
- `C:/Users/Danila/AndroidStudioProjects/Nimbo/app/src/main/java/com/danila/nimbo/MainActivity.kt` — modified
- `C:/Users/Danila/AndroidStudioProjects/Nimbo/app/src/main/java/com/danila/nimbo/network/UpdateManager.kt` — modified
- `C:/Users/Danila/AndroidStudioProjects/Nimbo/app/src/main/java/com/danila/nimbo/QuickControlsActivity.kt` — modified
- `C:/Users/Danila/AndroidStudioProjects/Nimbo/app/src/main/java/com/danila/nimbo/service/VpnQuickSettingsTileService.kt` — modified
- `C:/Users/Danila/AndroidStudioProjects/Nimbo/app/src/main/java/com/danila/nimbo/ui/components/ConnectionErrorDialog.kt` — modified
- `C:/Users/Danila/AndroidStudioProjects/Nimbo/app/src/main/java/com/danila/nimbo/ui/components/GlassCard.kt` — modified
- `C:/Users/Danila/AndroidStudioProjects/Nimbo/app/src/main/java/com/danila/nimbo/ui/components/GlassSection.kt` — modified
- `C:/Users/Danila/AndroidStudioProjects/Nimbo/app/src/main/java/com/danila/nimbo/ui/components/MangaStyle.kt` — modified
- `C:/Users/Danila/AndroidStudioProjects/Nimbo/app/src/main/java/com/danila/nimbo/ui/components/NebulaMorphicDialog.kt` — modified
- `C:/Users/Danila/AndroidStudioProjects/Nimbo/app/src/main/java/com/danila/nimbo/ui/components/NimboOperationPhrase.kt` — new
- `C:/Users/Danila/AndroidStudioProjects/Nimbo/app/src/main/java/com/danila/nimbo/ui/components/PostUpdateDialog.kt` — modified
- `C:/Users/Danila/AndroidStudioProjects/Nimbo/app/src/main/java/com/danila/nimbo/ui/components/QrCodeDisplayBottomSheet.kt` — modified
- `C:/Users/Danila/AndroidStudioProjects/Nimbo/app/src/main/java/com/danila/nimbo/ui/components/QrScannerScreen.kt` — modified
- `C:/Users/Danila/AndroidStudioProjects/Nimbo/app/src/main/java/com/danila/nimbo/ui/components/SettingsComponents.kt` — modified
- `C:/Users/Danila/AndroidStudioProjects/Nimbo/app/src/main/java/com/danila/nimbo/ui/components/UniversalPrimitives.kt` — new
- `C:/Users/Danila/AndroidStudioProjects/Nimbo/app/src/main/java/com/danila/nimbo/ui/components/UpdateDialog.kt` — modified
- `C:/Users/Danila/AndroidStudioProjects/Nimbo/app/src/main/java/com/danila/nimbo/ui/components/VpnConnectButton.kt` — modified
- `C:/Users/Danila/AndroidStudioProjects/Nimbo/app/src/main/java/com/danila/nimbo/ui/screens/AppProxySettingsScreen.kt` — modified
- `C:/Users/Danila/AndroidStudioProjects/Nimbo/app/src/main/java/com/danila/nimbo/ui/screens/CrossPlatformSyncScreen.kt` — modified
- `C:/Users/Danila/AndroidStudioProjects/Nimbo/app/src/main/java/com/danila/nimbo/ui/screens/HomeScreen.kt` — modified
- `C:/Users/Danila/AndroidStudioProjects/Nimbo/app/src/main/java/com/danila/nimbo/ui/screens/NimboMiniApp.kt` — modified
- `C:/Users/Danila/AndroidStudioProjects/Nimbo/app/src/main/java/com/danila/nimbo/ui/screens/ProfilesScreen.kt` — modified
- `C:/Users/Danila/AndroidStudioProjects/Nimbo/app/src/main/java/com/danila/nimbo/ui/screens/SubscriptionDetailsDialog.kt` — new
- `C:/Users/Danila/AndroidStudioProjects/Nimbo/app/src/main/java/com/danila/nimbo/ui/screens/UpdateScreen.kt` — modified
- `C:/Users/Danila/AndroidStudioProjects/Nimbo/app/src/main/java/com/danila/nimbo/ui/theme/Color.kt` — modified
- `C:/Users/Danila/AndroidStudioProjects/Nimbo/app/src/main/java/com/danila/nimbo/ui/theme/Theme.kt` — modified
- `C:/Users/Danila/AndroidStudioProjects/Nimbo/app/src/main/java/com/danila/nimbo/ui/theme/UniversalTheme.kt` — new
- `C:/Users/Danila/AndroidStudioProjects/Nimbo/app/src/main/java/com/danila/nimbo/utils/NotificationManager.kt` — modified
- `C:/Users/Danila/AndroidStudioProjects/Nimbo/app/src/main/java/com/danila/nimbo/utils/PreferencesManager.kt` — modified
- `C:/Users/Danila/AndroidStudioProjects/Nimbo/app/src/test/java/com/danila/nimbo/ui/theme/UniversalThemeTest.kt` — new

## Earlier cloud/sync verification — before mobile-composition correction

**PASS** `gradle-final-cloud-sync.log`: BUILD SUCCESSFUL in 4m 24s; 120 tasks (36 executed, 84 up-to-date).

- `:app:testDebugUnitTest`: **448 tests / 84 suites, 0 failures, 0 errors, 0 skipped**.
- `:app:assembleDebug`: PASS, three unsigned APKs (universal/arm64-v8a/armeabi-v7a).
- `:app:assembleRelease`: PASS, including R8 and release vital lint, same three unsigned variants.
- `:app:compileDebugAndroidTestKotlin`: PASS, seven added UI contracts compiled; not executed.
- Both universal APKs fail `apksigner verify` with missing signature, as expected for explicitly unsigned outputs. No signing/deployment/install/commit was performed.
- Output metadata confirms `1.3.0-beta.1`, versionCode 18. Exact APK paths and hashes plus test totals are in `verification-results.json`.
- Source checks PASS; final source hashes match `changed-files.json`. Gradle window released.
- Nonblocking existing/deprecation warnings remain. Native device screenshots, physical VPN/ping/update/sync end-to-end and accessibility/large-font route-by-route QA remain outstanding. Backend sync/core implementation was not changed; no Mihomo support is claimed.

## Mobile composition correction after visual feedback

The previously successful build was not accepted as visual parity. Native Home has now been structurally corrected against the actual mobile reference (not the desktop hero). The 76dp control and extra monitor/total-card hierarchy are superseded by the centered 132/118 control, single real elapsed instruction, plain selected row, compact metadata/actions, and large-metric standalone plots. See MOBILE-PARITY-REVIEW.md for the comparison and explicit non-parity/device limits. Native source remains `app/`-only. No fake timers, metadata, quotas, countries or graph traces were imported.

Final mobile-parity build result is recorded below. Do not use earlier build timestamps or the shared render as verification of the corrected native source.

### Final corrected native build — PASS

`gradle-mobile-parity.log`: **BUILD SUCCESSFUL in 4m 18s**, 120 tasks (31 executed, 89 up-to-date).

- Full debug unit suite: **448 tests / 84 suites, zero failures/errors/skips**.
- Debug and release assembly: **PASS**, six unsigned APKs total; R8 and release vital lint included.
- Instrumentation compilation: **PASS**, eight new contracts (not device-executed), including 132dp ring/118dp button and standalone 96dp chart regions.
- Both universal APK signature checks confirm unsigned output. Version remains **1.3.0-beta.1 / code 18**.
- Final 31 source/test file hashes verified; APK hashes and exact paths refreshed in `verification-results.json`.
- `check-preservation.py`, `check-cloud-sync.py`, and source-only `check-mobile-composition.py`: **PASS**.
- **Gradle FREE. Native device screenshots / pixel-parity / physical VPN-ping-sync-update QA are still unverified.** The shared screenshot is not native rendering evidence. See `MOBILE-PARITY-REVIEW.md` for actual reference comparison and specific remaining differences.

## Android ownership freeze

**app/ source frozen after the successful mobile-parity build.** No further Android edits or Gradle commands are pending from this worker. Main owns the remaining shared geometry regression run; the Gradle window remains FREE.

The final native-source build and limitations above are the handoff record: 448 unit tests, unsigned debug/release, eight instrumentation contracts compiled but not executed. No actual Android render screenshot exists for this pass. The shared Compose render was used only for reference comparison and is explicitly not native Android screenshot evidence. Absence of a device leaves physical rendering, accessibility/large-font/insets and VPN/ping/sync/update end-to-end validation outstanding. No signing, deployment, commits or shared-source edits were performed by this worker.
