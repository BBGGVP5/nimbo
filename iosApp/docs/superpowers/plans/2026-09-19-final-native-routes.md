# Final reachable native UI / build feasibility plan

**Goal:** complete the reachable iosApp UI audit and narrow production improvements, then freeze native UI for a confirmed Apple build.

**Scope:** iosApp writes only; shared reads for notification mapping. No VPN/core/tunnel edits, no dormant-shell rebuild, no CI dispatch, push, upload, signing or remote command.

- [x] Save immutable 106-file baseline under `iosApp/build/final-native-routes-2026-09-19/` before edits.
- [x] Inventory NimboApp → RootView → ComposeScreen, all 28 native notification handlers, nested sheets, system surfaces and dormant exclusions; machine-check mapping with the current read-only Kotlin host.
- [x] Add red source tests for compact-height navigation, labeled native subscription tools with large-type layout, compact scanner preview, readiness close hit target, unchanged functional methods and scanner controller.
- [x] Change only `NimboTabBar.swift`, `ProfilesContainerView.swift`, `NimboQrScannerView.swift`, `RootView.swift` presentation. Preserve action closures, disable rules, deletion confirmation, bridge, camera lifecycle and glass accessibility fallback.
- [x] Read local workflow/scripts, local host configuration and cached IPA Info.plists; document a confirmed-next-step build route, including ad-hoc/ldid behavior and upload implications. Do not execute.
- [x] Run syntax/source suites; preserve old baselines and narrowly document previous test scope exceptions. Write exact changed paths, feasibility limits, UI-freeze and Apple verification checklist.

All relative paths are inside `C:/Users/Danila/AndroidStudioProjects/Nimbo/iosApp/` unless stated otherwise. Windows source verification is not an Apple build. Execute inline; no commits.

Reachable backup audit also adds only completion/error notifications through the existing channel; restore/storage operations are unchanged. Latest user gate: real Mihomo integration is required before whole-app final builds; GoBridge remains main/Pascal-owned.
