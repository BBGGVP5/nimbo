# Shared UI / integration completion pass — 2026-09-20

## Actual changes

- Statistics is now a lazy list with adaptive, wrapping metric pairs and metadata. It uses the same neutral measured speed chart as Home rather than an unrelated green bar graph.
- Disconnected counters no longer masquerade as a completed session: show newest recorded session, or an explicit empty state. Current counters remain visible only while connected.
- Single-point speed/memory histories do not fabricate a ramp or filled triangle.
- Subscription ping/refresh actions can wrap independently. Narrow/large-type headings stack their actions without squeezing the title.
- Automatic fastest-server action is semantically disabled during probing and when no servers exist; no enabled-but-no-op button. Server-count pluralization corrected.
- New native inspection decoder consumes wire API1 for Mihomo into existing lossless document/declared graph models. It checks request identity, exact original text and caller-computed digest, rejects invalid typed fields and keeps secret-bearing native error messages out of result strings. This is an import boundary, NOT a runnable engine or completed app integration.

## Verification state

- Initial run: 97 shared tests, 96 pass / 1 advanced appearance interaction failure (Pauli-owned; handed back for fix). Four new statistics/responsive tests passed; 18 production Compose statistics frames rendered. Viewed 390/dark and320/light large-type frames.
- Subsequent heading/auto-action fix, fifth UI regression and four new native decoder tests await serialized integrated rerun by shared-advanced owner.
- Product versions verified: 20 fields agree on1.3.0-beta.1; Android18/iOS180.
- Baseline, exact scoped UI patch and source fingerprints retained here. New native boundary files are not replacements for the original preflight models.

## Not claimed

These renders are production shared Compose on JVM, not native iPhone/Android device screenshots. No final APK/IPA/installer was produced by this main pass. Actual Mihomo runtime, platform VPN ownership, core selector/import/group wiring, consolidated build freeze and device traffic tests remain integration gates. iOS remote build permission requested; no source upload or workflow dispatch yet. No release/site/Telegram publication.

## Consolidated rerun

Android owner ran `:shared:compileKotlinDesktop :shared:desktopTest :app:testDebugUnitTest :app:compileDebugKotlin :app:compileDebugAndroidTestKotlin` serially after the corrections. Verified XML and log: shared102/102 tests PASS (including5main UI and4native decoder tests), Android456/456 JVM tests PASS, Android production/instrumentation Kotlin compilation PASS. Log: app/docs/universal-redesign/reachable-surfaces/gradle-verified.log. Instrumentation was compiled, not executed on a device.

Desktop Home was returned to its owner for a direct comparison against the current universal-v2 preview following user feedback; no final UI freeze is claimed for desktop yet.

Final shared rerun after optional native diagnostic path handling: **103/103 tests PASS**. `shared-final-test.log` records the full run. Gradle window released. The extra root-path case follows native API's actual `omitempty` field, not a changed YAML policy.

Native golden integration: consumed the actual source-built Go helper's `tools/native/mihomo-core/testdata/inspect-wire-v1.json`, hashed exact YAML bytes independently with SHA256, verified declared dynamic group/provider and presentation metadata. Added `hidden`/`icon` to the model without fetching icon URLs or changing raw source. Final suite **104/104 PASS** (`native-wire-test.log`). Scoped hashes are `native-boundary-sha256.json`. This checks real Go→Kotlin import-wire compatibility, still not mobile VPN runtime readiness.

Desktop updated production screenshot inspected at1440x1000 and1024x900: composition closer to current universal-v2, cloud retained, step memory history/actual captured sample-time axes, compact pending-telemetry state. Screenshot uses explicit synthetic IPC fixture (no VPN traffic claim). Final frontend verification/report belongs to desktop owner.

Native CLI smoke: independently executed source-built Windows helper after verifying binary SHA against its own build manifest; actual inspect preserved the exact public fixture bytes, SHA and dynamic provider reference (`native-cli-check.json`). This is a candidate-component check, NOT final source freeze: a subsequent sourceFiles audit found runtime.go had changed during ongoing native hardening. Native owner/backend owner notified; final manifest must be regenerated and reverified after their edits stop. Product version gate still passes20fields.
