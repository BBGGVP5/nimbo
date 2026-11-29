# Production shared/iOS preview parity — 2026-09-23

Status: source implementation ready for the coordinator's integrated Gradle run. No Gradle or Apple build was executed by this worker. No production render is claimed in this handoff.

## Build integration owned by coordinator

Add to `shared/build.gradle.kts` commonMain dependencies:

```kotlin
implementation(compose.components.resources)
```

Add at top level:

```kotlin
compose.resources {
    packageOfResClass = "com.danila.nimbo.shared.resources"
}
```

This worker owns `shared/src`, not the shared build script, so these two build declarations were not edited here. Nine full font TTFs and both OFL licenses are present in commonMain/composeResources and iosApp/Nimbo/Fonts. Android and desktop consume Compose resources. iOS Compose reads the native application's bundled TTFs directly: the existing manual XCFramework build does not invoke Compose's Xcode resource sync task. SwiftUI registers the same files with CoreText before creating RootView.

## Integrated verification and real screenshots

Run the shared desktop test suite when the Android worker is ready:

```powershell
.\gradlew.bat :shared:desktopTest
```

Relevant tests: `NimboPreviewParityTest`, `NimboRedesignInteractionTest`, `NimboSettingsRedesignInteractionTest`, `NimboRedesignRenderTest`, and common `NimboRedesignTest`.

New capture output is `shared/build/reports/preview-parity-2026-09-23/shared/`:

- `390-dark-text1.0-home.png` and light counterpart: actual production Compose home.
- `390-home-universal.png`: baseline for pixel comparison against restored Material/Dotted/Signal/Manga and compact-button preferences.
- 320×640 at **system font scale 2.0**, 390×844, and 768×1024: home, profiles, settings, activity in both themes.
- `390-text1.0-provider-info.png` and `320-text2.0-provider-info.png`: actual production dialog, including a close-target bounds assertion.

The capture is shared mobile content hosted by Skia, with native navigation omitted exactly as on the iOS host. It does **not** show rendered SwiftUI/Liquid Glass. Review the generated PNGs rather than treating nonempty PNG tests as visual approval. Existing shared tests additionally exercise settings selectors, update dialogs, routing editors, imports, and cancellations.

## Concrete changes

- A single universal matte canvas and surface style. Legacy state cannot select another background, card geometry, or compact connection bar. Appearance exposes theme/color and text accessibility; operational settings remain.
- Centered unboxed hero; brand/version plus theme/import header; connection-state-only cloud; real session duration; selected-server route; subscription expansion and independent ping/refresh/info actions.
- Real quota bar only when the provider has supplied a limit; responsive four-fact provider dialog; provider description stays in information. Real provider URLs replace the fixed support link.
- Native tabs match preview: Home, Profiles, Activity, Settings. Nested routes map to Settings without resetting navigation. Glass belongs to the floating native bar, with solid accessibility fallback; native top safe area is respected.
- iOS startup discards retired layout keys; backup and sync no longer export/restore them. Theme/accent and operational preferences remain. The sync wire shape stays compatible with older peers.
- Refreshing shared profile state no longer discards the current update/download or metrics state.
- Timeout accepts decimal seconds (including comma), saves milliseconds at the bridge, and results remain ms. Invalid or out-of-range input cannot be saved.
- Golos Text body and Manrope headings are bundled for offline use in shared and SwiftUI. Existing native update/sync/import/diagnostic pages inherit the native typography.

## Local evidence and limitations

`iosApp/docs/preview-parity-2026-09-23/source-checks.json`: 48/48 source/asset checks passed. This includes Swift grammar against the starting baseline, notification forwarding, provider data wiring, font hashes, and unchanged operational files. It is not Swift typechecking.

Four existing Python suites ran 48 tests. Current: 40 passed, 8 failed. Virtual replay against the saved starting files: 41 passed, 7 failed. The one new failure requires the old `ViewThatFits` cloud/wordmark brand arrangement; the brand now always stacks wordmark/version and wraps vertically. The seven other failures already existed. They concern old source expectations in ping/storage and old immutable scope baselines. They were not masked or rewritten outside ownership. See the exact test IDs in `existing-tests-comparison.json`.

No Swift, swiftc, xcodebuild, or xcodegen is installed on this Windows host. `scripts/ci/build-unsigned-ios.sh` explicitly requires Darwin and builds the shared iOS framework before XcodeGen/Xcode. On an Apple host, regenerate the framework and Xcode project, verify all Fonts/*.ttf reach the app bundle, compile, and capture phone/iPad/Dynamic Type/Reduce Transparency. No remote upload or build dispatch was performed.

The existing iOS repository represents one imported profile/subscription, so the UI uses its real count; it does not invent the preview's multiple demo subscriptions. The dormant HomeContainerView is not routed by RootView. ControlWidget is outside this worker's ownership; there is no NimboWidgets directory in the inspected workspace.

`changed-paths.json` lists exact source/assets written. `source.patch` gives the source diff against `baseline/`; this workspace is not a Git checkout. Unrelated pre-existing edits are retained.
