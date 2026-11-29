# Android profile and settings completion

**Goal:** Fix the concrete native Android screenshots: truthful server metadata/flags and balancers, compact explicit profile controls, clear Auto mode on Home, finished routing/apps/About.

**Architecture:** Preserve production callbacks, routing modes, subscription data and explicit Auto semantics. Presentation changes must not change VPN rules or confuse provider balancers with Nimbo Auto. No private subscription access or invented metadata.

## Tasks / ownership
- [x] Parent: NimboMiniApp.kt, UniversalPrimitives.kt and new presentation helpers/tests: server title/description/flag, favorite in overflow, icon-only ping/refresh, explicit full-width expand/collapse control, Home Auto representation, About sections. Preserve sibling hit targets.
- [x] Worker: RoutingScreen.kt and AppProxySettingsScreen.kt: compact current-mode summary, radio-like routing profiles, overflow actions, progressive disclosure of technical data/system-exclusion help, adaptive application controls. Keep all actual callbacks/settings.
- [x] Worker: subscription parsing/model/viewmodel path: locate missing provider auto-balancers, retain valid records and transport definitions; distinguish notices and synthetic mode. Add fixtures and regressions, no network/private data.
- [x] Parent: remove Why-disconnected card from Activity, not diagnostic logs.
- [x] Validate full Android unit tests, instrumented compilation, shared tests and APK assembly after source freeze. Instrumented/native visual validation remains unavailable; do not claim it ran.

## Verification / delivery
- Final `:app:testDebugUnitTest :shared:desktopTest :app:compileDebugAndroidTestKotlin :app:assembleDebug`: BUILD SUCCESSFUL.
- Android JVM: 494 tests, zero failures/errors/skips. Shared desktop: 110 tests, zero failures/errors/skips.
- Instrumented UI tests compiled only. Emulator/native visual validation and live provider/LTE failover were not run.
- Regression exposed Cyrillic flag inference relying on runtime word-boundary behavior; replaced with explicit country-token delimiters.
- New provider fixture compares raw config structure using Gson (project JSONObject does not expose similar).
- Debug APK verified by apksigner and new DEX symbols; source checksums stable after final build.
- Delivery: artifacts/android-profile-polish-2026-09-23/Nimbo_v1.3.0-beta.1_profiles_debug.apk; details in delivery.json / verification-complete.log.
