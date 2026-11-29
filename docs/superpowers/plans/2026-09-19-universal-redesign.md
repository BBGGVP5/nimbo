# Universal Nimbo redesign implementation plan

**Goal:** Replace the legacy presentation throughout Android, iOS, desktop and Nimbo-site with the agreed restrained monochrome interface while preserving working VPN, ping, update, subscription, import and settings behavior.

**Architecture:** Four platform slices share the contract below, not mock backend data. Android keeps native controllers, iOS keeps its Swift/Compose bridge and native sheets, desktop keeps React/Tauri actions, website keeps Express/PHP release resolution. Main owns shared Compose and integration checks; platform workers own disjoint native/site trees. Published 1.2.0 remains immutable; development stays 1.3.0-beta.1.

**Tech Stack:** Android Kotlin/native UI, Kotlin Compose Multiplatform, SwiftUI/WidgetKit, React/TypeScript/Tauri, HTML/CSS/JS/Express and PHP mirror.

## Shared visual and interaction contract

- Source reference: `artifacts/design-preview/universal-v2`. Port composition/tokens, never its invented state, fake timers, servers or measurements.
- Dark: canvas #121212, panel #1c1c1c, raised #262626, ink #f1f1f1, secondary #a0a0a0, border #303030, accent #e8e8e8 with dark label. Light: canvas #f5f4f1, white panel, ink #202020, secondary #676767, border #dededb, black accent. Semantic errors/success remain distinguishable.
- Brand: new white cloud/swoosh from assets/branding/1.3.0-beta.1, no old blue lock. Existing poster in old style is historical marketing, not redesign input.
- Comfortable density: 16px mobile side margins, 12–16px card spacing, 16–20px card radius, 44dp/pt minimum interactive targets; restrained shadow, no decorative aura or huge empty hero.
- Home: explicit connection button; selected server; connected-only speed and memory graphs. Subscription header toggles server list; separate accessible info action opens quota/provider/description/support details. Ping and refresh remain independent controls and do not toggle or change selection.
- Mobile composition specifically follows the approved unboxed centered hero: nimbo wordmark, theme/import controls, status/title, 132dp outline with 118dp connection control, selected-server divider row, compact subscription metadata and labeled tools, then full-width charts with large metrics. Do not transplant the desktop connection card onto mobile. Cloud replaces power only when actually connected.
- Unified mobile tabs Home/Profiles/Apps-or-Routing/Settings in floating safe-area-aware panel. iOS uses native glass where available with accessible/reduced-transparency fallback. Desktop sidebar becomes rail/bottom navigation at narrow width, aligned connection and subscription sections, charts below.
- All settings, nested pages, update prompts/download/progress/error sheets, dialogs, menus, empty/loading/error states adopt same primitives. Preserve advanced settings (TLS, DNS, MTU, all ping methods, routing, background, diagnostics, backup/sync), exposing details progressively rather than deleting behavior.
- Custom menus have keyboard/focus/Escape support where applicable. Respect reduced motion, text scaling and scroll; no content hidden under navigation or modal edges.
- Preserve explicit saved preferences and real actions. New installs use coherent default appearance; older decorative style options must not leak legacy shells into the new default.

## Platform work

- [ ] Android worker: inventory native routes/dialog factories; apply shared surfaces/navigation/home/subscription/update redesign; compile debug/release/instrumentation and run unit tests. Record uncovered screens, no blanket completion claim.
- [ ] iOS worker: native tab bar, sheets/update/diagnostics surfaces and bridge boundary; coordinate with main-owned shared Compose. Compile/source-test where supported, report Apple toolchain/device limits.
- [ ] Desktop worker: React/Tauri shell/pages/dialogs/update/tray/installer; responsive checks 360/768/1024/1440/1920px and short windows; run tests and production frontend builds.
- [ ] Site worker: all public pages/docs/download/helper/admin surfaces and PHP mirror, brand/favicon; preserve live release resolver and stable1.2.0 download truth; run npm check/test, browser checks. No deployment.
- [ ] Main: shared Compose design primitives/home/profiles/settings/update and default visual state. Add regression tests for interaction contracts; run shared tests after Android Gradle window.
- [ ] Integration: inspect screenshots and list verified/remaining screens. Check version metadata and icon consistency, real callbacks and no accidental public deployment.

## Verification deliverables

Each slice must leave a changed-file inventory, commands/results and screen coverage under its own docs. Source tests are not substitutes for physical VPN or Apple compilation. Final report distinguishes shipped-source changes, successful builds, rendered previews and device-only checks. Preserve unrelated existing edits; never reset whole directories or blindly commit all changes.

## Follow-up progress after the user requested continuation

- Shared mobile composition has been corrected to the actual centered preview, not the initial desktop-card adaptation. Shared suite: 87 tests passing; headless render evidence is not a native device screenshot.
- Android active TLS/DNS/MTU/ping settings now use adaptive neutral controls and full wrapping descriptions. Final follow-up: 451 JVM tests, unsigned debug/release and instrumentation compilation pass. Main independently reran the preservation checks. See `app/docs/universal-redesign/nested-network-followup/REPORT.md`; physical layout/VPN validation is still open.
- iOS scanner ownership/cancellation and native long-label/wordmark layout corrected in four production files. Main reviewed the actual serial-queue/MainActor split and reran all11 new structural tests. Total source verifier93/93;13 existing startup regressions remain passing. Swift typecheck, Apple compilation, portable Swift execution and physical camera/sheet validation remain open. See `iosApp/docs/scanner-follow-up-2026-09-19.md`.
- Desktop short-window/dialog/menu follow-up passes50 frontend tests and36 browser checks. Main visual inspection caught a white-on-white Routing Save label; the owner corrected its inverse token and added8 computed-color assertions across themes/sizes/enabled-disabled states. Main inspected the regenerated narrow screenshot and confirmed readable text. The follow-up frontend is built, but the earlier native installer predates these four follow-up changes and must not be presented as containing them.
- Site now has an explicitly labelled, responsive, interactive animated product preview instead of the text-only startup panel.42 geometry combinations and autoplay/manual/reduced-motion scenarios pass from both source and the new ZIP extraction; full site171/19 regression and PHP/HTML84-page matrix pass. New archive is `C:/Users/Danila/Documents/Nimbo-site/release/nimbo-site-php-html-1.3.0-beta.1-animated-preview-2026-09-19.zip`. No deployment; demo data is never product/VPN evidence.

Whole-platform visual acceptance and device release gates remain open; completion of these bounded slices is not a claim that every rare retained route has been rebuilt and physically verified.
