# Support report preview implementation plan

> **For agentic workers:** Execute task-by-task. User explicitly authorized parallel agents during implementation; Android, iOS, desktop and startup/auto-selection have disjoint file ownership.

**Goal:** Let users inspect and manually share a bounded diagnostic snapshot from normal settings on Android, iOS and desktop.

**Architecture:** Keep export local and read-only. Android reuses its schema-projected snapshots; desktop uses a strict metadata allowlist; iOS projects event records onto typed stage/level/timestamp fields rather than exporting arbitrary log text. Preview and export must contain identical content. No connection, subscription refresh, upload, or settings write occurs.

**Tech Stack:** Kotlin/Compose, SwiftUI/Foundation actor, React/TypeScript; existing unit and browser harnesses.

## 1. Android
Files: `SupportDiagnosticStore.kt`, new `SupportReportPreview.kt`, new `SupportReportSection.kt`, existing `DeveloperSettingsSection.kt`, `NimboMiniApp.kt`, new `SupportReportPreviewTest.kt`.
- [x] Bound snapshots before export, preserving complete JSON rather than truncating it:
```kotlin
internal fun boundedSupportSnapshot(value: String): String =
    if (value.toByteArray(Charsets.UTF_8).size <= 32 * 1024) value
    else "{\"available\":false,\"reason\":\"size_limit\"}"
```
- [x] Add versionCode to report; prepare all file previews on Dispatchers.IO. Store files and preview strings as one immutable result. Cancellation is rethrown; failed preparation clears previous files. Explicit share button uses only the prepared files.
- [x] Route diagnostics section 13 to report section 14 and keep developer entry delegating to the same component. Use a bounded scrollable preview with file selectors, not multi-megabyte Compose text.
- [x] Test exact boundary and oversize Unicode input:
```kotlin
assertEquals("x".repeat(32768), boundedSupportSnapshot("x".repeat(32768)))
assertTrue(boundedSupportSnapshot("я".repeat(32768)).contains("size_limit"))
```
Run `:app:testDebugUnitTest --tests '*SupportReport*' --tests '*SupportDiagnosticRedactorTest*'`, then `:app:compileDebugKotlin`.

## 2. Desktop
Files: new `src/lib/supportReport.ts`, `src/components/SupportReport.tsx`, tests and browser fixture; modify `TunnelLogs.tsx` and Settings diagnostics link wording.
- [x] Project only version, OS family/version, connection-state enum, mode enum, preferred core enum, nonnegative counts and level histogram. Exclude IDs, credentials, hosts, full preferences and log text. Unknown values become null, never stringified errors.
- [x] Test adversarial status/device/log fields and unknown enum values using node:test + existing TS transpilation harness. Assert JSON never contains sentinel secrets.
- [x] Add modal preview with explicit clipboard copy. Collect with a bounded read timeout; cancellation/unmount invalidates late results. Report is immutable until regenerated; no polling updates the preview.
- [x] Test dark/light at 360 and 1100px, preparation failure, Escape/close, absence of automatic copy/upload, and exact copied preview using Playwright. Run `npm run build` and focused node tests.

## 3. iOS
Files: `Shared/NimboDiagnostics.swift`, `Nimbo/DiagnosticsView.swift`, new Foundation-only projection helper and Swift tests.
- [x] Use JSONDecoder on each event line, project only recognized level/stage and validated timestamp. Drop message/metadata/process/code fields. Limit events and encoded bytes; expose omissions explicitly. Export manifest with version/build/revision/platform and safe summary, not raw provider payloads.
- [x] Build a prepared report (URL plus exact preview string) on diagnostics actor. Show selectable bounded preview with ShareLink only after successful preparation. Do not perform synchronous file reads on MainActor or provider IPC during preparation.
- [ ] Foundation tests cover malformed records, unknown enum values, sentinel secrets, bounded event count and encoded report. Run available source contract suite locally; record that Swift compiler/device validation needs macOS/iPhone.

## 4. Verify and mirror
- [x] Inspect diffs and UI evidence; run focused tests above and `git diff --check`.
- [x] Copy only listed feature files back to primary if pre-edit hashes still match; verify byte identity. Preserve unrelated changes and existing settings changes. No release upload, Git push or commit in this stage.

Smart auto-selection remains a separate runtime change after report work; this stage does not claim to improve connection reliability.


## Verification checkpoint (2026-10-15)
- Android support/redactor unit tests: 17 passed; Kotlin debug compilation passed (Avicenna). No emulator/device share-sheet run.
- Desktop support privacy/deadline tests + settings/core-selection tests: 23 passed.
- Desktop support browser fixture: 7 passed (360/1100px, dark/light, clipboard failure, unavailable sources, cancelled generation); screenshots inspected.
- Desktop production settings: 18 browser cases passed; secondary routes: 80 browser cases passed. Production TypeScript/Vite build passed.
- iOS support source contracts: 4 passed. Foundation-only executable tests added but not run here: Swift/Xcode unavailable. iOS release/device validation is outstanding.
- Report scope is deliberately explicit: desktop metadata/counts, iOS app events only, Android existing schema-projected snapshots. No automatic uploads, no new VPN connection behavior.
- Cleanup is a separate request. Inventory found about 151.68 GiB of regenerable caches/old heap dumps; execution policy blocked the deletion command before execution. A manually invocable, dry-run-by-default PowerShell script was saved under the primary .codex-tmp/cleanup-20261015 folder. Do not claim space freed.

Integration: 22 report files mirrored to primary only after baseline SHA-256 verification. New report files match byte-for-byte. Existing settings work and unrelated native resources preserved. No release artifacts replaced.


## Final integration checkpoint
- Real Gradle integration: 47/47 tests passed (support report/redactor/cache plus auto-selection policies), `:app:compileDebugKotlin` passed. Log: primary `.codex-tmp/support-reports-20261015/android-integration.log`.
- Windows `cargo check -p nimbo-ui --lib --offline -j 2` passed twice, including final startup log changes. Six native event tests against actual cached windows-sys 0.59 passed, four startup integration contracts passed. This verifies code, not the affected user's white-window reproduction.
- Android ranking review retained bypass priority among viable candidates on restricted networks because existing verification history is not network scoped. iOS/desktop auto-selection parity remains pending.
- Windows duplicate activation and Android ranking files (8) mirrored with before-hash validation. Current support-report files (22) remain identical between canonical and primary.
- No APK/IPA/installer packaged, no release replaced, no installed VPN changed. iOS device/build validation remains pending. Cleanup command did not execute: do not report reclaimed disk space.
