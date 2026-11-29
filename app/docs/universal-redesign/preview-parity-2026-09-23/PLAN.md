# Android universal-v2 parity implementation plan

**Goal:** Match the approved mobile composition across native Android routes without changing VPN/network behavior.
**Architecture:** Keep MainActivity → NimboMiniApp and existing feature callbacks. Replace user-facing legacy layout choices with one neutral presentation, shared row/dialog primitives, and the preview typography. No changes outside app/src and this handoff directory.
**Tech Stack:** Kotlin, Jetpack Compose, native Android.

- [x] Preserve starting copies of touched files (workspace has no Git metadata).
- [x] Home: mandatory 118dp circle / 132dp outline; all subscriptions; compact selectable server rows; real status and connected-only charts.
- [x] Settings: grouped navigation root and nested pages, replacing the old grid/tabs; preserve feature entry points.
- [x] Appearance: theme/color/accessibility only; same implementation on both entry paths; ignore legacy layout preferences at theme boundary.
- [x] Typography/surfaces: bundled Golos Text/Manrope; flat panel, raised controls, wrapping text, adaptive action groups.
- [x] Provider information: identity, facts, description, real support/site actions.
- [x] Audit update/sync/import/routing/apps/diagnostics and dialogs, remove remaining visible legacy presentation.
- [x] Source/syntax checks and emulator inventory only; no Gradle. Deliver inventory and explicit runtime screenshot/interaction checks for coordinator.

Reference images inspected with view_image: android-preview.png, mobile-comparison.png, android-ping-320.png, ios-provider-info.png, desktop-settings.png. HTML/CSS/app.js are the composition reference, never production data.

Implementation/source audit finished. Native compile, screenshot and interaction verification remain explicitly pending in HANDOFF.md. No under-hood scope added; VPN, update and sync engine callbacks were retained.
