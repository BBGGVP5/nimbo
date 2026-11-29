# Shared settings redesign QA

Updated: 2026-09-20. Scope: seven owned shared settings UI files, `shared/src/desktopTest/kotlin/com/danila/nimbo/shared/ui/NimboSettingsRedesignInteractionTest.kt`, and this report. The initial test-only follow-up was expanded by main into the advanced production UI pass below. Bridge, models, build configuration, native code and other workers' tests remain untouched by this worker.

## Advanced coverage follow-up — 2026-09-20

**Verified: full `:shared:desktopTest --max-workers=1 --no-daemon` passed in 51s: 98 tests across 19 suites, zero failures/errors/skips.** Settings interaction tests: 15/15. Main's latest StatsCompletion tests: 5/5. Log: `artifacts/shared-settings-advanced/final-test.log`. The previous 67-test snapshot below is historical. Production changes are limited to the owned shared settings UI files; common primitives/models, native iOS/Android and other tests remain with their owners.

Baseline was captured before editing under `artifacts/shared-settings-advanced/baseline/`: seven source snapshots, the 12 previously inspected settings PNGs and `manifest.json` with SHA-256 hashes. These are genuine pre-change source/render artifacts; no baseline image was redrawn.

Concrete gaps addressed:

- Import submit and destructive-confirmation actions now live in the fixed dialog footer. Long content cannot scroll the sole confirmation/submit action out of view. Confirmations have an explicit “Отмена”; a long dialog heading is visually limited to two lines while its complete text remains in semantics.
- Module and routing-profile cards place their names above a separate action row, instead of squeezing names between edit/info/toggle controls. Module descriptions are reachable through a separate info action.
- Module/profile editors guard unsaved changes on their local back action. Cancelling the confirmation preserves the draft; explicitly discarding performs no save/create callback.
- The existing profile `ruleOrder` is now reachable through a selector with the two values already implemented by the routing engine. Save still uses the existing profile callback and preserves identity, builtin flag and all six rule lists.
- Settings toggles expose one named Switch semantics action for the entire setting row. The visual switch no longer creates a second anonymous accessibility/keyboard target; info remains independent.
- Long toast titles have bounded layout and long messages scroll within a maximum 240dp toast, keeping dismissal reachable. Update loading/progress stays based on supplied bridge status; no busy state is inferred and no simulated progress is added.

Six advanced scenarios were added to the existing owned test class (**15 test methods total**). They exercise all appearance selectors/HEX/sliders/reset keys; routing DNS and named toggles; module info, toggle, copy/export/save/delete and discard; routing profile identity/all rule lists/domain strategy/rule order/reset/discard; multiline and alternate import paths; and notification filters/delete/clear/long-error toast. New scenarios run in light and dark themes at 320×480 with textScale 1.25. They produced **32 additional `advanced-*` PNGs**, bringing this suite's settings artifacts to **44**. All 44 settings frames were visually inspected, including the refreshed 12 selector/update frames. No blocking overlap or unreachable modal footer was found; long page content intentionally continues below the viewport.

Clickable test actions request production keyboard focus before invoking OnClick and, when needed, invoke the actual ancestor ScrollBy handler before asserting a visible target of at least 44dp. Main's first 97-test run exposed one fixture issue: restoring focus after closing a selector does not necessarily trigger another bring-into-view request. The fixture now handles that case via production scrolling instead of invoking clipped controls or weakening the geometry assertion. This improves reachability checks over directly invoking off-screen actions; it still does not replace physical pointer/IME or device screen-reader QA. All 40 callbacks remain instrumented to detect side effects. The existing settings tests remain in the suite.

Source checks: Kotlin PSI reported zero syntax errors across all seven owned production files and the expanded test; per-file callback and literal preference-key comparison against the captured baseline found no missing callback/key. The coordinated full runtime/render/focus/scroll run above now verifies these edits. Gradle is finished and the window was released to Android through main. Main's forthcoming Mihomo inspection wire decoder is not covered by this snapshot and requires a subsequent integrated run.

### Current artifact review and handoff

| Frame pair (light/dark, 320×480, textScale 1.25) | Verified |
| --- | --- |
| Appearance details | Wrapped labels, controls/reset actions and section hierarchy remain readable after scrolling. Fixture records exact slider values without echoing every style preference into its render state. |
| Module/profile long names | Names use the full card width; actions remain reachable by scrolling rather than compressing names between icons. |
| Module info/delete/discard; profile reset/discard | Long headings are bounded; confirmation/cancel remains fixed and visible. Cancel preserves drafts and makes no save/delete/reset call. |
| Routing DNS/strategy/order | Actual selected values, radio semantics and independent info actions remain visible. |
| Import empty/multiline | Disabled/enabled submit states are correct; submit and close remain outside the scrolling body. Clipboard/file/QR paths invoke their independent callbacks. |
| Notifications/clear/long error toast | Filters and long content wrap; clear requires confirmation; toast dismissal stays visible while its message scrolls. |
| Existing selector/update 12 frames | Small-screen header/footer geometry and honest supplied download/error status remain correct. |

Changed production files in this advanced pass: `NimboSettingsScreen.kt`, `NimboAppearanceControls.kt`, `NimboAddProfile.kt`, `NimboModulesScreen.kt`, `NimboRoutingProfilesScreen.kt`, `NimboNotifications.kt`. Owned `NimboRoutingScreen.kt` is unchanged in this pass and benefits from the shared owned toggle improvement. The owned interaction test and this report are also updated. Latest failure repair changed only the owned test helper.

No production test hooks, new bridge parameters, TLS behavior, timeout units, preference-key migrations or Mihomo API changes were introduced. Physical IME/touch and device screen-reader QA remain platform follow-ups; desktop semantics/render tests do not establish those results. Final artifact builds remain with main/platform owners after their freeze.

## Previous verified execution snapshot

**Main's full `:shared:desktopTest` run passed on the integrated sources.** Verified against `artifacts/shared-redesign-full.log` and the XML files under `shared/build/test-results/desktopTest/`:

- Build: **BUILD SUCCESSFUL in 1m 2s**.
- Full suite: **67 tests across 16 suites; 0 failures, 0 errors, 0 skipped**.
- `NimboSettingsRedesignInteractionTest`: **9 tests passed**, including the independent connection-history route assertion.
- `NimboRedesignTest.connectionButtonUsesCloudOnlyForEstablishedConnection` is present in the successful XML results. Both compact and round production connection buttons use the integrated `connectionIcon` contract.
- Settings artifacts: **12/12 PNGs generated and individually visually inspected** at 320×480, `textScale = 1.25`, in light and dark themes. Actual directory: `shared/build/reports/ui-1.3.0-redesign/shared-settings/`.
- Main's redesign directory contains 60 additional frames, for **72 frames in the new-design artifact tree**. This worker's visual approval covers the 12 settings frames only; older smoke-test artifact directories are not included in that count.

This successful run precedes the newly requested busy-phrase component integration. A final full shared-suite rerun is needed after main finishes that change. No speculative busy/progress state or simulated progress was added to settings during this QA pass.

### Visual inspection of all settings frames

| Frame pair (light and dark) | Observation |
| --- | --- |
| `selector-top` | Header, visible options and close action fit the 320×480 frame. Selection is visible; no text overlap. |
| `selector-bottom` | Final option “Сигнал” is visible. Header and close action remain stationary and fully reachable. |
| `update-progress` | Version/status and supplied 37% progress render correctly. The page continues below the viewport and is scrollable; the screenshot intentionally shows its initial scroll position. |
| `update-error` | Real supplied error text wraps legibly in the error color, with download/release actions and channel controls below. This frame captures the later scroll position after returning from release info. |
| `update-channel-modal` | Both channels, independent info actions, selected checkmark, header and close action fit without clipping. |
| `update-release-info-modal` | Full explanatory text wraps inside the dialog; heading and close action remain visible. |

No blocking visual defect was found in these 12 frames. Passing semantics tests verify actual callbacks and modal geometry; physical touch, platform keyboard/IME and screen-reader behavior still require device QA.

### Source audit and run history

- All 30 distinct callbacks used by the original seven UI files remain referenced, with no missing callbacks per file. All 28 literal preference callback/key pairs remain; the slider-dispatched `textScale` key is also retained.
- All 40 `NimboUiActions` callbacks are instrumented by the new test fixture, including unrelated VPN/server/import/module operations. Exact call-list assertions detect extra operations.
- Kotlin PSI reported zero syntax errors in the seven production files and the nine-scenario test. Earlier 14 source-contract checks passed; these source checks have now been supplemented by the successful main-owned compile and full test run above.
- This worker's initial authorized full run stopped before tests at the duplicate `internal` declaration in `NimboDesignSystem.kt`; main fixed it. A subsequent worker run passed production compilation but was cancelled when main took the Gradle window. Neither preliminary attempt is counted as a test pass.

## Production changes covered by the source audit

| File under `shared/src/commonMain/kotlin/com/danila/nimbo/shared/ui/` | Coverage |
| --- | --- |
| `NimboSettingsScreen.kt` | Settings index and General, Appearance, Subscription, Ping, Backup, Updates, About pages; URL validation; selector and info dialogs; real update status/error/progress text; separate fixed dialog header/footer and scrolling body. |
| `NimboAppearanceControls.kt` | Theme and accent selectors, custom HEX, style sliders, resets and toggles. Explicit legacy options and persisted keys retained. |
| `NimboAddProfile.kt` | Link/configuration, clipboard, file and QR import; bounded dialog and production primary action. |
| `NimboModulesScreen.kt` | Module enable/edit/save/copy/export/delete, parser warning counts, deletion confirmation and keyboard dismissal. |
| `NimboRoutingProfilesScreen.kt` | Selection/edit/reset, description in info, all six rule lists, domain strategy and routing flags. |
| `NimboRoutingScreen.kt` | Profile/module destinations, bypass-local/sniffing controls and all DNS presets. |
| `NimboNotifications.kt` | Toast and history, all four kinds including activity, individual deletion and whole-history clear confirmation. |

The callbacks retained are `onCheckUpdate`, `onClearNotifications`, `onCopyText`, `onDeleteModule`, `onDeleteNotification`, `onDownloadUpdate`, `onExportBackup`, `onExportModule`, `onImportBackup`, `onImportClipboard`, `onImportFile`, `onImportSubscription`, `onOpenAbout`, `onOpenDiagnostics`, `onOpenProfileSettings`, `onOpenScreen`, `onOpenSync`, `onOpenSystemSettings`, `onOpenUpdate`, `onRefreshProfile`, `onResetRoutingProfiles`, `onSaveModule`, `onSaveRoutingProfile`, `onScanQr`, `onSelectRoutingProfile`, `onSetAppearance`, `onSetPing`, `onSetRouting`, `onSetUpdate` and `onToggleModule`.

## Persisted contracts

- Appearance: `accentHex`, `backgroundMotion`, `backgroundPalette`, `backgroundStyle`, `brightness`, `connectStyle`, `corners`, `elementStyle`, `haptics`, `navIconMotion`, `pingAfterRefresh`, `pingOnLaunch`, `refraction`, `refreshOnLaunch`, `showMemoryWidget`, `showSpeedWidget`, `statusParticles`, `themeMode`, `transparency`, and slider-dispatched `textScale`.
- Ping: `protocol`, `display`, `timeoutMs`, `url`. Methods remain `nimbo`, `tcp`, `http_get`, `http_head`, `icmp`; displays remain `numeric`, `bars`, `both`, `dots`. The UI labels timeout values in **seconds**, including a persisted 1500 ms custom value as 1.5 s; callback values remain integer **milliseconds**. Ping result presentation remains in milliseconds. URL drafts are not persisted on edit or navigation cancellation.
- Routing: `bypassLocal`, `sniffing`, `dns`; DNS keys `cloudflare`, `google`, `adguard`, `system`. Profile saves retain `globalProxy`, `bypassLocalIp`, `domainStrategy` and `directSites`, `directIp`, `proxySites`, `proxyIp`, `blockSites`, `blockIp`.
- Updates: `channel`, `notify`; channels `beta`, `stable`. Numeric progress is derived only from supplied status text containing a percentage. Plain download/error text is shown as supplied; no progress simulation, automatic retries or release resolution changes.

## New production-semantics tests

Tests use `ImageComposeScene.semanticsOwners`, `getAllSemanticsNodes(mergingEnabled = true)` and the actual `SemanticsActions.OnClick` handlers. Text entry uses `SetText`; dialog scrolling uses `ScrollBy`. There are no production test hooks, copied UI implementations, reflection or bypass calls directly into preference handlers. The fixture echoes successful ping/channel/theme writes back into `NimboUiState`, while recording every bridge callback.

| Test | Assertions |
| --- | --- |
| `everySettingsSubpageOpensAndReturnsWithoutCallingTheBridge` | All seven pages and the update banner open real page content; back/navigation alone produce no callback. |
| `pingSelectorsSaveExactlyOneOriginalKeyValueAndCancelDoesNotSave` | All five methods, five timeout presets plus custom 1500 ms, all four displays; exact ordered callback/key/value counts; cancel preserves state. |
| `customUrlDraftCancelValidationSaveAndPresetUseProductionField` | Real field SetText; navigation discards unsaved draft; incomplete host disables Save; explicit save trims whitespace once; preset selection saves its real URL; cancel does nothing. |
| `updateActionsAndChannelAreIndependentAndStatusUsesRealState` | Check/download/release callbacks once each, channel and notify keys, supplied 37% progress, supplied download error, no retry on rendering an error. |
| `systemSubscriptionBackupAndAppearanceActionsKeepTheirCallbacks` | System VPN, sync, profile settings, refresh, backup export/import, about, diagnostics, system settings, routing/notifications destinations and theme save. |
| `connectionHistoryOpensOnlyStatsWithoutChangingPreferencesOrVpn` | General → Connection history emits exactly one `onOpenScreen(STATS.wireName)` callback; the complete callback list and UI state prove independence from preference writes and VPN actions. |
| `descriptionsStayInInfoAndClosingInfoDoesNotSaveOrPing` | Nimbo Ping explanation is absent from the page, appears in info, and closes without persistence or network callbacks. |
| `lightAndDarkUpdateDialogsFitSmallLargeTextViewportWithoutStartingDownload` | Light/dark 320×480, textScale 1.25; update channel and release-info dialogs have visible header/body/44dp close; cancellation starts no operation; update progress/error screenshots. |
| `lightAndDarkSmallLargeTextSelectorKeepsHeaderAndCloseOutsideScrollingBody` | Light/dark 320×480, textScale 1.25; long background selector scrolls to last option; header and 44dp close stay stationary and in bounds; no preference write on close. |

All numeric values, URLs and version labels in the tests are explicit fixtures, not claims about production servers or available releases. Semantics action invocation bypasses physical pointer hit testing. These tests exercise production handlers and dialog geometry, but do not replace touch, keyboard/IME, screen-reader or physical-device QA. Keyboard arrow/Escape behavior is present in production source but is not exercised by this semantics-only suite.

## Verified render artifacts

The successful run generated **12 PNG files** under `shared/build/reports/ui-1.3.0-redesign/shared-settings/`:

For each `light` and `dark` theme:

- `<theme>-320x480-text125-selector-top.png`
- `<theme>-320x480-text125-selector-bottom.png`
- `<theme>-320x480-text125-update-progress.png`
- `<theme>-320x480-text125-update-channel-modal.png`
- `<theme>-320x480-text125-update-release-info-modal.png`
- `<theme>-320x480-text125-update-error.png`

All 12 files were individually opened and inspected in this QA pass. The update dialogs tested here are the production shared channel selector and release-info dialog. Native iOS installer/download/share sheets are outside this desktop scene and require the iOS owner's verification.

## TLS and native bridge boundary

The redesign and this follow-up do not change `NimboUiState`, `NimboUiActions`, `IosComposeController.kt`, VPN configuration generation or native controllers. The audited settings files introduce no TLS, certificate-validation, transport, MTU or tunnel-policy writes. The existing `onOpenProfileSettings` callback remains connected to the native profile settings action; `onSetPing` and `onSetRouting` retain their existing bridge routes. No unavailable TLS control is simulated in shared UI.

This establishes that the shared UI/bridge API contract was preserved; it is **not** a test of TLS negotiation, certificate validation, native settings persistence or working VPN traffic. Native TLS/transport screens and update/about/backup sheets remain integration checks for their platform owners.

## Final integration rerun (after busy-component changes and Gradle coordination)

From the repository root, with the normal desktop target enabled (do not pass `nimboIosOnly=true`):

```powershell
.\gradlew.bat :shared:desktopTest --tests 'com.danila.nimbo.shared.ui.NimboSettingsRedesignInteractionTest' --no-daemon
```

Compile/runtime failures, if any, should remain visible and be resolved in the test or reported as production findings; do not skip dialog tests or weaken assertions to claim a pass. Review any changed PNGs after that successful rerun. Append its actual command results to this report; do not assume the previous successful snapshot covers new production changes.
