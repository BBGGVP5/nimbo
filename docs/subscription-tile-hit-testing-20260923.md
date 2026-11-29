# Subscription tile hit testing — 2026-09-23

## Fix and scope

Android's old subscription panel passed `Modifier.clickable` into `NimboPanel`, whose Material `Surface` uses the non-clickable overload. Inspection of the cached Material 3 1.5.0-alpha26 source confirmed that overload appends a pointer-input layer. The subscription panel now uses `Surface(onClick = onToggle)` directly, with the same shape, colors, border and elevation. The two embedded headers are plain content in that disclosure surface; their separate Info/Menu actions remain clickable. The header still supports an explicit callback for standalone callers.

The shared/iOS subscription component previously assigned disclosure only to its header Row. Disclosure and expansion semantics now belong to the existing `NimboSurface(onClick = onToggle)` wrapper, covering padding, quota, labels, and footer. Provider details remain in Info, as before.

Desktop Home and Subscriptions share `SignalProfileCard`. Its article now delegates non-interactive body clicks to disclosure. Interactive descendants, including disabled buttons and SVG children, are excluded. The complete expanded server region is excluded, including whitespace. Events bubbling from React portals outside the article are rejected. The original header button retains keyboard disclosure. No decorative toggle was added.

Disabled Compose clickable targets retain their native consumption behavior: inspection of cached Foundation 1.12.0 confirmed down/up are consumed regardless of `enabled`, while callbacks run only when enabled. Coordinate tests explicitly cover disabled targets rather than assuming semantic disabled state proves correct hit testing.

No Mihomo/core/model/store/profile-management implementation was changed. No device install or phone UI launch was performed. One targeted shared Gradle run was explicitly handed off to this worker after the parent's first build stopped; no concurrent Gradle runs were started.

## Frozen production files

Mobile root: `C:/Users/Danila/AndroidStudioProjects/Nimbo`

- `app/src/main/java/com/danila/nimbo/ui/components/UniversalPrimitives.kt`
- `app/src/main/java/com/danila/nimbo/ui/screens/NimboMiniApp.kt` — exactly two subscription-header callback arguments changed to `null`.
- `shared/src/commonMain/kotlin/com/danila/nimbo/shared/ui/NimboUniversalComponents.kt`

Desktop root: `C:/Users/Danila/Desktop/nimbo-app-main`

- `apps/ui/src/pages/profiles/SignalProfileCard.tsx` — used by both HomeSubscriptions and SignalProfiles. Those consumers need no edits.

## New regression files

- `app/src/androidTest/java/com/danila/nimbo/ui/components/SubscriptionTilePointerTest.kt`: root-coordinate down/up events on header text, header blank space, description, quota, footer, outer padding; exactly-once checks in both states; nested info/ping/refresh/menu; disabled ping/refresh/menu; both production server-row components.
- `shared/src/desktopTest/kotlin/com/danila/nimbo/shared/ui/NimboSubscriptionPointerTest.kt`: scene pointer press/release for touch and mouse, body regions and padding; disabled ping; independent refresh/info; Home and Profiles expansion/server-selection integration.
- Desktop `apps/ui/tests/browser/subscription-tile.html`, `subscription-tile.tsx`, `subscription-tile.vite.mjs`, `tsconfig.subscription-tile.json`, and `subscription-tile.README.md`: isolated production-component fixture, type-check configuration, and coordinate QA procedure.

Existing `UniversalInteractionTest.kt` is unchanged. The new suites avoid directly invoking semantic OnClick actions.

## Evidence and limitations

- Kotlin **2.3.20** PSI syntax parsing: all three changed mobile production files and both new Kotlin test files passed with **0 syntax errors**. This is not compilation or test execution.
- Desktop `node node_modules/typescript/bin/tsc --noEmit`: **PASS**.
- Desktop `node node_modules/typescript/bin/tsc --noEmit -p tests/browser/tsconfig.subscription-tile.json`: **PASS**, including the fixture.
- Existing desktop `node --test tests/universal.test.mjs`: **4/4 PASS**. These check shared desktop regressions; they are not browser pointer tests.
- Parent's first full build compiled Android production successfully and ran 113 shared tests; one new integration test failed because it tapped the first "Provider" label on Home, which belongs to the connection panel rather than the subscription tile. The two direct pointer tests already passed.
- After the parent stopped Gradle and authorized a targeted rerun, the test alone was corrected to locate the subscription-header tag, tap its coordinates, and assert expansion before server selection. `:shared:desktopTest --tests '*NimboSubscriptionPointerTest*'`: **BUILD SUCCESSFUL, 3/3 PASS**, including touch/mouse body regions, disabled actions, and Home/Profiles server selection. Preserved evidence: `shared-pointer-targeted.log` and `shared-pointer-targeted.xml` in the snapshot directory. No production change was needed for this test failure.
- Snapshot diff review confirms the mobile edits stay within the declared subscription scope and the two MiniApp callsites.
- **Parent CUA browser fixture pointer/keyboard QA passed on 2026-09-23.** Following the worker's initial unavailable-browser result, parent opened tab 6. Missing fixture CSS dependencies were corrected with production stylesheet imports only. Top blank space, timestamp, quota, side padding and header each toggled once (1–5). Ping/Refresh glyphs incremented their respective counters without disclosure; disabled targets changed nothing. Server selection incremented its counter, while disabled/blank server regions did nothing. Info description/close and disabled menu items did not toggle; Settings incremented its counter. Header Enter/Space advanced disclosure counts to 6/7. Final counters: `toggles=7, ping=1, refresh=1, menu=1, server=1, collapsed=false, busy=true`. Parent closed the tab and stopped Vite session 96858. This verifies the isolated production component, not native desktop IPC integration.
- **Parent's final full Gradle rerun succeeded in 1m 6s.** Verified current XML results: Android JVM **500/500 PASS**, shared desktop **113/113 PASS**, no failures/errors/skips. Android instrumentation Kotlin compiled and the debug APK assembled successfully. Evidence: `artifacts/mihomo-profile-tile-2026-09-23/android-build-final.log` (the earlier `android-build.log` intentionally retains the initial test failure).
- Parent copied and verified the APK signature: `artifacts/mihomo-profile-tile-2026-09-23/Nimbo_v1.3.0-beta.1_profile-tile_debug.apk`; verification evidence is `apk-signature.log` in the same directory. This is a debug APK. Android instrumentation execution on a device remains unverified; no device installation or UI launch occurred.

Source snapshots, per-file diffs, the plan, and SHA-256 freeze manifests are in `.codex-tmp/mihomo-tile-20260923`. `android-shared-freeze.json` records the initial handoff. After the authorized test-only correction and successful targeted run, `android-shared-freeze-v2.json` records the final handoff. Production hashes are unchanged between these freezes; only `NimboSubscriptionPointerTest.kt` changed. The parent was explicitly notified that all five files were re-frozen and its full Gradle run could resume.

Final report update changed this documentation only. No further Android/shared production or test edits were made after the second freeze.
