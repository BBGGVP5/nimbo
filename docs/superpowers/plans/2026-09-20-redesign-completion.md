# Complete reachable redesign, then build

**Goal:** Finish the remaining active Android/iOS/desktop screens and dialogs against universal-v2, verify actual callbacks/layouts, then produce fresh builds from the reviewed source.

**Architecture:** Native Android app/, native iOS iosApp/, desktop checkout and shared advanced screens have disjoint owners. Main owns shared primitives/home/profiles/integration. The finished animated website remains unchanged. Existing protocol engines, routing policy, signing material, preference keys and published releases are not rewritten by visual work.

**Tech Stack:** Compose/SwiftUI/React-Tauri; JVM and browser render/interaction tests; Android Gradle, Windows Cargo and existing Apple build workflow where available.

## Acceptance

- [ ] Each platform lists reachable routes, callback-opened modals and OS-owned surfaces; distinguish dormant code. Every active surface is either redesigned now or linked to inspected earlier evidence, never merely declared complete from a theme change.
- [ ] Home matches centered mobile / aligned desktop composition. Cloud is connected-only; subscription expand/info/ping/refresh are independent; telemetry uses actual supplied data.
- [ ] Settings/advanced controls, imports, update states, sync, notification/log/diagnostic/statistics/apps/routing and their dialogs consistently use the new layout, readable actions, scroll/focus and responsive spacing. No fake settings, actions, measurement or core picker.
- [ ] Verify empty/loading/error/long-list states, width320/390/768/1440/1920 where relevant, short windows, light/dark, textscale1.25; native-device-only checks remain explicitly separate.
- [ ] After source review and platform readiness, freeze edits, run integration/version checks, then fresh final builds. Build inventory records source fingerprints, artifact hashes, architecture/version/signing status; old installers are not reused as new output.
- [ ] iOS build requires an actual Apple toolchain; find an existing authorized route. Do not silently upload workspace/secrets or claim a source parser is an IPA build.

## Files and ownership

- Main: shared/ui/NimboDesignSystem.kt, NimboUniversalComponents.kt, NimboHomeScreen.kt, NimboProfilesScreen.kt, NimboAppShell.kt and corresponding shared tests/report.
- Shared advanced: NimboSettingsScreen.kt, NimboAppearanceControls.kt, NimboAddProfile.kt, NimboModulesScreen.kt, NimboRoutingProfilesScreen.kt, NimboRoutingScreen.kt, NimboNotifications.kt and their tests.
- Android: app/ only; full callback inventory and remaining native layouts.
- iOS: iosApp/ only; native sheets, bridge presentation and toolchain feasibility without changing networking policy.
- Desktop: C:/Users/Danila/Desktop/nimbo-app-main; remaining secondary pages/dialogs, responsive production captures, then final native packaging.

## Execution / verification

1. Snapshot pre-edit source and compile a coverage table from actual route/notification/action dispatch; note evidence paths per row.
2. Add regression cases for concrete missing/overflow/interaction behavior; implement UI changes without mutating backend semantics.
3. Main reviews actual source changes and rendered evidence; return defects to their owner before source freeze.
4. Serialize Gradle through app/docs/universal-redesign/GRADLE-WINDOW.txt. Shared suite runs before Android final assembly. Desktop frontend tests/build precede native packaging.
5. Validate all19 version fields with tools/release/check-versions.py. Native builds are local-only unless a required remote build route is explicitly agreed. Do not publish GitHub/Telegram/site or sign with a substitute key.

No skill for a worktree is available and mobile/desktop checkouts have no Git metadata. Preserve scoped baselines/diffs rather than pretending to have a clean Git commit or resetting directories.

## Mihomo integration added by user

- [ ] Real pinned native engine, full original-YAML profiles/groups/providers, lifecycle and selectable capabilities across Android/iOS/desktop before calling final builds complete. No fake readiness from parser-only models.
- Pascal owns tools/native/mihomo-core and NEW native helpers; Dirac owns desktop backend crates/service/src-tauri; Wegener owns desktop frontend only. Mobile UI owners integrate after actual contract and compatible single Go runtime.
- Reproducible minimal protobuf go directive patch approved: no source changes beyond go1.20 to1.22, with provenance/hash/diff and license records.
- Isolated loopback tests may start proxies; no host TUN/routes/DNS/firewall/system-proxy changes for tests. Device networking verification remains an explicit separate gate.
