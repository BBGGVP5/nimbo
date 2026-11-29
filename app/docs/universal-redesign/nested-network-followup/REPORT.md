# Active nested network-settings followup

Ownership: app/ only; no core/Mihomo, backend, ping-algorithm or saved-preference changes. Fresh baseline captured for this followup, not rebased against earlier redesign.

## Audit before edits
- Live path: Settings section picker index 10 -> AdvancedSettingsSection -> AdvancedConnectionSettingsCard. TLS Fragment, packet fragmentation/MTU-1280 and VPN DNS/IP mode live here; no separate TLS/DNS/MTU destinations exist in NimboMiniApp.
- Live ping path: Settings picker index 2 -> PingSettingsSection. NimboPingSettingsScreen also wraps this section in the retained PingSettings destination dispatch; no present navigateTo(PingSettings) caller was found, so this is not counted as a separate user-reachable entry.
- Defect 1: DNS/IP choices are fixed to 48dp with weighted one-line ellipsized labels and white selected text over light accent.
- Defect 2: PingSettingsWideRow reserves 98/116dp even for short content; choice rows are fixed 56dp; protocol and safety explanations are line-clipped. Three equal-width URL presets squeeze long labels.
- Defect 3: Advanced steppers compete with the title for horizontal width, while TLS/MTU descriptions truncate after two lines. The live URL field uses NebulaInputField, which inherits style-dependent gradient/dot backgrounds from settingsRowBackground.

## Correction
A stateless NetworkSettingsControls primitive family supplies adaptive stacked/inline rows and choices, opaque neutral input/control roles, 48dp minimum hit targets, radio semantics and untruncated wrapping. Advanced TLS/MTU toggles and DNS/IP choices adopt it. The existing stepper limits/callback implementation stays unchanged. Ping factories use the same layout; URL presets wrap and the field no longer inherits decorative gradients. Full protocol ordering, URL validation, timeout control, DNS/IP mapping and persistence callbacks are retained.

Shared row factories also serve two subscription-settings rows/choices; their wrapping changes with the same stateless primitives, but their callback bodies are not changed. Retained standalone PingSettingsScreen and generic legacy PingSegmentedControl elsewhere are not rewritten.

## Verification plan / limits
Run the complete Android unit suite and compile debug/release/instrumentation unsigned. Three new JVM layout-policy tests cover narrow/large-type and wide layouts. Four instrumentation contracts cover 320dp / 1.25 text scale, selection dispatch, full explanations, disabled toggles, URL pass-through and wide mode; compilation is not device execution. No native device QA or rendered screenshots are claimed.

Build results and precise followup changed-file inventory will be appended after verification. Gradle window is coordinated through the parent GRADLE-WINDOW.txt.

## Exact followup source/test changes

- `C:/Users/Danila/AndroidStudioProjects/Nimbo/app/src/androidTest/java/com/danila/nimbo/ui/components/NetworkSettingsInteractionTest.kt` — new
- `C:/Users/Danila/AndroidStudioProjects/Nimbo/app/src/main/java/com/danila/nimbo/ui/components/NetworkSettingsControls.kt` — new
- `C:/Users/Danila/AndroidStudioProjects/Nimbo/app/src/main/java/com/danila/nimbo/ui/screens/NimboMiniApp.kt` — modified
- `C:/Users/Danila/AndroidStudioProjects/Nimbo/app/src/test/java/com/danila/nimbo/ui/components/NetworkSettingsLayoutTest.kt` — new

`baseline-hashes.json` captures all app source/resources at followup start. `baseline/` contains the inspected source snapshots. `followup.patch` is this followup alone, including newly added files; it is not the entire earlier redesign diff. `check-preservation.py` verifies scope, unchanged AdvancedSettingsSection and stepper control bodies, preference assignment targets/values, protocol/display order, probe URLs/validation and timeout callback. It also regenerates the exact inventory and patch.

## Commands

```powershell
$env:JAVA_HOME='C:/Program Files/Android/Android Studio/jbr'
./gradlew.bat --init-script app/docs/universal-redesign/unsigned.init.gradle :app:testDebugUnitTest :app:assembleDebug :app:assembleRelease :app:compileDebugAndroidTestKotlin --console=plain
python app/docs/universal-redesign/nested-network-followup/check-preservation.py
```

First full build passed with 451 tests. A final source-review adjustment retains Switch semantics while disabled, with a guarded callback and Material enabled=false. The full command is rerun after that correction in `gradle-final.log`; only that final result will certify final source. No source edits are pending during the final run.

## Final result — PASS / Gradle FREE

`gradle-final.log`: **BUILD SUCCESSFUL in 1m 59s**, 120 tasks (19 executed, 101 up-to-date).

- **451 unit tests / 85 suites**, 0 failures/errors/skips; includes the three new layout-policy tests.
- **Debug + release assemblies PASS**, six unsigned APKs; R8 and vital release lint included.
- **Instrumentation compile PASS**, four new UI contracts. They have **not** been executed on a device.
- Both universal APK signature checks confirm unsigned output. Metadata remains **1.3.0-beta.1 / versionCode 18**; exact APK paths/hashes in `verification-results.json`.
- Followup preservation check PASS: precisely four source/test files changed; all other captured app source/resources unchanged. Advanced settings state/persistence callbacks and stepper logic are byte-equivalent after line-ending normalization. Protocol/display ordering, health URLs, validation and timeout callbacks retained.
- `followup.patch` and `changed-files.json` reflect final source, including disabled Switch semantics. Original earlier-redesign inventory was not overwritten.
- **No backend, ping algorithm, preference-store, core/Mihomo or shared-source changes; no signing, deployment or commits.**
- **No native device QA, screenshots, pixel-parity or accessibility-service runtime claim.** Narrow/large-text policy was unit-tested; actual Compose wrapping/interaction contracts were compiled only. Physical 320dp/1.25, large-font scrolling and real VPN/ping behavior still need a device pass.

This app-only followup is complete at source/build level; no further edits or Gradle commands pending from this worker. Window released in the parent GRADLE-WINDOW.txt.
