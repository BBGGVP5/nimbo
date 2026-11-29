# Shared production interface — 1.3.0-beta.1

## Implemented

- Shared neutral dark/light/OLED palette and flat panels. Existing explicitly stored accents and style keys are preserved. New installs no longer start decorative background/particle work.
- Compact connection control and selected-server row. The new brand cloud replaces the power glyph **only in connected state**; both classic and compact controls retain the disconnect callback and accessible label. Pending/error states never use the connected cloud.
- Subscription accordion, independent ping/refresh/info, provider description only in the separate information dialog. Full server list is lazy-rendered; search, favorites, sorting and auto-selection use existing actions/data.
- Speed/memory monitoring only during an established connection. Chart containers grow with text instead of clipping to fixed heights.
- Restyled settings, nested selectors, notifications, routing, modules, imports and update information; see `shared-settings.md` for detailed action tests.
- iOS native navigation reserves its actual bottom safe area. Shared pages use 16dp bottom padding in that host, rather than a second 116dp navigation reservation. Compose-hosted navigation retains 116dp. Content caps at 840dp; shared navigation at 520dp.
- Session history remains reachable from General → Monitoring even when native iOS uses Routing as its third tab.
- Connection captions are secondary decorative text. Their composition-scoped timer stops when the operation leaves the screen/state. Real status remains primary; no completion, measurements or progress are fabricated. The native update/sync owners handle their authoritative busy state; arbitrary shared status strings are not reinterpreted as progress.

## Verification

`artifacts/shared-redesign-full.log` records a successful full `:shared:desktopTest` run: 67 tests, zero failures/errors/skips, including production semantics interactions and 60 page/state renderings. This snapshot includes cloud-connected controls, all settings tests, native-host padding and chart sizing, but precedes the final decorative-caption addition; final rerun is required and will be recorded separately.

Production Compose images: `shared/build/reports/ui-1.3.0-redesign/`.
Settings/dialog images: `shared/build/reports/ui-1.3.0-redesign/shared-settings/`.

The scenes use explicit test fixtures, not production fake servers or network results. Render tests prove layout execution and interactions exercised by the tests, not actual VPN connectivity, native safe-area integration or Apple compilation. No native iOS screenshots are claimed.

Version cross-check: `python tools/release/check-versions.py v1.3.0-beta.1 --desktop-root C:/Users/Danila/Desktop/nimbo-app-main` verified all 19 product fields; Android code 18, iOS build 180.

## Boundaries

The existing shared model exposes one active subscription and has no provider-logo URL field. Initials represent that actual provider; no fictitious logos/multiple subscriptions were added. Native Android/desktop have their own richer models. Core switching/Mihomo is a separate integration and is not claimed by this UI work.

Published 1.2.0, release assets and public deployment remain unchanged. Real-device VPN/notification/keyboard/accessibility/update-install verification is still required before release.

## Preview-parity correction after user review

The first source pass incorrectly applied the compact desktop-style connection card to mobile. It is **not** the accepted final visual. The live shared home now follows `artifacts/design-preview/universal-v2/ios-preview.png` and `android-preview.png`: nimbo wordmark with theme/import actions; unboxed centered state/title; 118dp power/cloud circle with 132dp outer outline; separate selected-server divider row; labeled ping/refresh controls and compact metadata; full-width charts with large metrics and neutral plots. The standalone routing card and legacy monitoring accordion were removed from Home; routing/history remain reachable through settings/native tabs.

The source model has no live elapsed-session clock or numeric quota fraction, so no demonstration timer or fake progress bar was copied. Render fixtures include explicit test quota/date fields but production only shows the real supplied values. iOS native glass navigation is outside the native-host headless screenshot.

Final command `:shared:desktopTest --max-workers=1 --console=plain`: **85 tests, zero failures/errors/skips**, including 18 new pure Mihomo-model tests (not a runnable core). Evidence: `artifacts/shared-redesign-final.log` (BUILD SUCCESSFUL,18s), XML results and regenerated 72 frames. Includes cloud/disconnect semantics, busy captions, preview-parity components, small/large views, light/dark settings/dialogs. Source fallback/platform rendering, device networking and Apple compilation remain separate checks.

Follow-up regression run: **87 tests, zero failures/errors/skips** (summed from all TEST-*.xml), `artifacts/shared-redesign-parity-regression.log` (BUILD SUCCESSFUL,14s). Includes a production-semantics geometry assertion for the centered mobile connection control (118dp minimum), nimbo header and labeled ping/refresh actions. This verifies the shared composition, not native Android pixel parity. The separate native Android correction builds successfully with 448 JVM tests; its eight instrumentation contracts are compiled but not device-executed.
