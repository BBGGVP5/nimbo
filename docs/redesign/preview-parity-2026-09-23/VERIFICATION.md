# Preview parity and follow-up fixes — 2026-09-23

## Implemented

- One universal layout, not an appearance-style selector: neutral surfaces, Golos/Manrope typography, grouped settings directory/detail navigation, subscription accordions and separate information actions. Only theme/accent and normal accessibility preferences vary.
- Desktop shell has global navigation, section breadcrumbs, current-layout appearance miniatures, restrained selection and rounded back/hover controls. Activity retains connections and logs. Existing actions use the production state and command handlers.
- Shared and Android home use a connected cloud button. The brand header stays compact; connection headings fit whole words on narrow screens with large text, rather than splitting `подключены`. Other text continues to respect system scaling.
- Shared settings no longer place a decorative chevron against an independent information button. Touch targets remain separate.
- Desktop probe configuration preserves effective local/provider TLS fragmentation, including provider opt-out. Hysteria raw templates remain intact. Changed configuration invalidates stale probe results.
- Desktop Auto resets failed-check history after session replacement and rejects cancelled checks. Existing three-failure/90-second stability thresholds remain; no new switching based on small latency fluctuations.
- Native iOS no longer emits a failure toast before asynchronous startup disconnect diagnosis completes. Existing generation guards, real-error mapping and 30-second watchdog remain.

## Verification

- Android: **461 unit tests passed**, debug APK assembly successful.
- Shared Compose: **110 tests passed**, including actual production component renders at 320/390/768 widths, light/dark modes, 200% text and all connection-state headings without intra-word wrapping or visual overflow.
- Desktop frontend: **57 tests passed**, TypeScript/Vite build successful; **144 browser layout checks** across routes, widths and themes, no document/main overflow or JavaScript errors. Ping settings persistence, detail back-navigation and subscription interactions exercised. Production IPC harness: **24 checks passed** with explicitly synthetic fixtures; no live VPN assertion.
- Desktop Rust: **33 targeted tests passed, 2 ignored**; details and pre-fix reproduction in `C:/Users/Danila/Desktop/nimbo-app-main/crates/native-probe-plan.md`.
- Windows Tauri: debug application built successfully with `npm run tauri -- build --debug --no-bundle`.
- Native iOS: **9 + 13 source-contract checks passed**. These do not execute Swift or NetworkExtension.

## Artifacts

- APK: `C:/Users/Danila/AndroidStudioProjects/Nimbo/app/build/outputs/apk/debug/Nimbo_v1.3.0-beta.1_universal_debug.apk` (debug-signed, not release).
- Windows: `C:/Users/Danila/Desktop/nimbo-app-main/target/debug/nimbo-ui.exe` (debug build, not installer).
- Shared production renders: `C:/Users/Danila/AndroidStudioProjects/Nimbo/shared/build/reports/preview-parity-2026-09-23/shared`.
- Desktop screenshots/logs: `C:/Users/Danila/Desktop/nimbo-app-main/docs/preview-parity-2026-09-23`.

## Limits — not claimed complete

Android emulator startup failed, including a netsimd.exe access violation. Native APK visual/device validation is therefore pending. Shared screenshots are actual Compose renders with test fixtures, not screenshots of an installed Android app or native SwiftUI host. No private subscription was contacted and no live LTE/ping/Auto failover guarantee is made. No Apple toolchain was available: no iOS build, IPA, simulator or device run. This is not a signed release and nothing was published.
