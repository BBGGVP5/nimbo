# Integration checkpoint — 2026-09-20

## Latest user correction: desktop closer to preview

Completed source correction against CURRENT artifacts/design-preview/universal-v2, not the earlier oversized design. Approved latest production React screenshots with explicitly synthetic QA IPC data. Home cloud/disconnect preserved; workspace bar, sidebar/grid, identity metadata, compact actions, measured charts/step memory/current-observed peak/timestamp axes match the reference more closely. Unknown telemetry uses compact waiting state; no empty memory tile.

Desktop frontend freeze:57 Node tests +production build;24 Home IPC/144 route/224 state-dialog checks pass. Bounded final production light-theme Cancel defect confirmed (1.15 contrast) and fixed (>=13.05);18 contrast+6 Connections checks pass. Home unchanged by last fix. Reports in desktop docs/redesign-completion-2026-09-19, including bounded-contrast/REPORT.md.

## Other verified source work

- Android remaining reachable tools/dialogs:456 JVM tests, debug and instrumentation Kotlin compile pass. No device execution. app/docs/universal-redesign/reachable-surfaces/REPORT.md.
- Shared UI+wire:104 tests pass; main statistics/lazy history/semantic/responsive fixes and native Go inspection golden bridge tested. docs/redesign/completion-main-2026-09-20/REPORT.md.
- iOS native reachable-source pass:35 source tests and93 checks; not an Apple compilation/device test. iosApp/docs/final-native-routes-2026-09-19.md.
- Version gate:20fields agree1.3.0-beta.1, Android18/iOS180.

## Mihomo: real progress, not full integration

Pascal owns tools/native/mihomo-core +new build helpers, pinned v1.19.31. Source-built actual managed Windows loopback runtime exists; native Go tests green at last observed candidate. Exact raw YAML/groups/providers, selection/refresh/delay/application rules/internal DNS implemented within documented admitted schema. Shared independently verifies its actual inspect golden with source SHA. This is not full upstream feature support.

Dirac owns desktop backend crates/service/src-tauri; real component Rust->child tests4PASS (traffic/select/delay/restart/provider/rule-provider/stop/cancel), earlier crate15 andconfig/command33 tests pass. Current mobile TUN and desktop TUN/host DNS/kill-switch capabilities remain unavailable, not silently routed via Xray. Frontend core picker/import/group wiring is NOT completed.

Native candidate binary6e740b09283df6cdd2bc0fe32fad80dcb3f1f541f3358218ab6f1583cc583888 independently passed CLI inspect smoke. Its subsequent sourceFiles audit found runtime.go changing during hardening, so it is NOT final freeze. Pascal must rebuild final manifest after edits; Dirac must stage exact final hash and rerun component tests. Do not distribute old candidate or old installer as completed release.

Mobile still needs actual sole-owner TUN/FD/socket protection/lifecycle and combined native packaging, additive full-YAML storage/import/backup/sync and real UI callbacks. Explicit handoffs: iosApp/docs/mihomo-ios-integration-handoff.md; app/docs/universal-redesign/reachable-surfaces/ANDROID-MIHOMO-HOOKS.md. Current StartIOS is a truthful unavailable gate, not implementation.

## Builds / publication

No final new APK/IPA/desktop installer from this complete source; existing installers/APKs predate some changes. Frontend bundle and native component helper are not final app packages. No GitHub release, Telegram or site publishing. iOS Actions source transfer/re-signable IPA build permission was requested asynchronously and not yet answered at this checkpoint. Windows has no Xcode/Swift. Keep stable1.2.0 untouched.

## Agents at checkpoint

UI owners frozen: Android01a0bae4-d71f-7d42-8459-53cee3a8cbd3, iOS01a0bae4-d7a3-77a1-90a3-705aa629e48e, sharedadvanced01a0bae5-6255-71c0-a010-ed612aebd12c, frontend01a0bae4-d819-7381-bcf9-5ff94bc0e413.
Still finishing bounded native/backend component freeze: Pascal01a0bb04-073a-7593-abac-878345b28496, Dirac01a0bae4-d894-7f03-b3f9-1271b62fc253. Reuse these; preserve ownership and baselines. Gradle FREE after104shared tests. Later owner reports supersede candidate status above when backed by actual frozen hash/tests.
