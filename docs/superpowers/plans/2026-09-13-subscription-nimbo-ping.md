# Subscription-wide Nimbo Ping Implementation Plan

> **For agentic workers:** Execute the owned tasks below in parallel as authorized; use available tools directly where optional execution skills are unavailable.

**Goal:** Measure each subscription server with its own HTTP GET route, without replacing the current VPN, and make Nimbo Ping the first/default method in the old 1.2.0 design.

**Architecture:** A diagnostic core must not share Xray's process-global lifecycle with the active VPN. Android uses a separate diagnostic process, iOS uses the app process separately from its tunnel extension, and desktop uses isolated CLI workers. Each target gets a validated proxy-only route and an independent result; never copy active-node latency to unrelated nodes.

**Tech Stack:** Kotlin/Compose, Swift/CGoInvoke API3, Rust/React, pinned LibXray/Xray26.9.9.

## 1. Shared default and descriptions (main)
- [ ] Add test `assertEquals("nimbo", NimboUiState().pingProtocol)` and change invalid/unset protocol expectation to `nimbo`; retain explicit `tcp` and legacy `http` -> `http_head`.
- [x] Run `./gradlew.bat :shared:desktopTest --tests '*NimboPingPresentationTest*'`; expect failures against TCP defaults.
- [ ] In `shared/src/commonMain/kotlin/com/danila/nimbo/shared/ui/NimboAppShell.kt`, set `val pingProtocol: String = "nimbo"`. In `NimboPingPresentation.kt`, set normalization fallback to `nimbo`.
- [ ] In `shared/src/iosMain/kotlin/com/danila/nimbo/shared/ui/IosComposeController.kt`, change both `pingText("protocol", "tcp")` calls to `pingText("protocol", "nimbo")`; never overwrite an existing stored value.
- [ ] Update `NimboSettingsScreen.kt` Nimbo description to `HTTP GET отдельно через каждый сервер`; keep Nimbo before TCP and clarify separate legacy active-route HTTP modes until those actually change.
- [ ] Run focused shared tests again, then all shared tests after integration.

## 2. Android worker
- [ ] Inspect pinned upstream `pingBatch` request/response and lifecycle tests before designing a process boundary; no second core in the VPN process.
- [ ] Add failing tests for separate target results, disconnected operation, active VPN preservation, unsupported/direct configurations, deadlines, cancellation, stale edits and defaults/ordering.
- [ ] Implement the worker/service in `app/src/main`, with no exported entrypoint, bounded queue and strict result identity. Use actual server configuration and TLS policy; no fallback to TCP or direct URL fetching.
- [ ] Route profile/all/one Nimbo actions through the worker and remove the connected-node-only restriction only for the new implementation. Preserve existing protocol IDs and explicit saved choices.
- [ ] Run Android unit tests and Kotlin compilation; coordinate the Gradle window with main. Do not sign APKs.

## 3. iOS worker
- [ ] Verify the app and extension process/runtime boundaries and the real `pingBatch` contract. Keep all diagnostic core creation out of the active tunnel extension.
- [ ] Add tests for per-target configuration identity, no direct fallback, bounded operation, cancellations and independent failures. Fix the failing native transport test without weakening security assertions.
- [ ] Implement app-side native batch probing and retain existing UI/notification interfaces where possible. Preserve selected VPN and explicit protocol choices.
- [ ] Run source contracts and native macOS/iOS typecheck through CI after review; report unsupported transports explicitly.

## 4. Desktop worker
- [ ] Add failing tests for default/ordering and independent per-server HTTP results while the active session remains unchanged.
- [ ] Implement bounded short-lived pinned CLI diagnostic workers in `apps/ui/src-tauri`, each with authenticated loopback listeners, proxy-only routing, TLS validation and cleanup on all exits.
- [ ] Wire per-subscription/all/one UI actions, update descriptions, preserve explicit preferences and old layout.
- [ ] Run Rust/UI tests and production build, report exact changed files.

## 5. Release integration (main)
- [ ] Verify upstream native `pingBatch` on real combined C ABI using local distinct proxy markers, direct-routing traps and one failed node; report limitations rather than weakening gates.
- [ ] Review platform patches and all tests. Retain current APK only as pre-correction evidence; request a rebuild only once corrected Android code is ready.
- [ ] Update release notes from verified behavior, sync allowlisted sources, inspect diffs, rebuild affected platforms and verify final artifacts before any stable publication.

The previous active-route-only plan is superseded for Nimbo Ping. Existing signed APKs and in-flight CI artifacts predate this correction and must not be published as final 1.2.0.

## 6. Confirmed feedback: estimated Nimbo Ping (2026-09-13)
User approved raw HTTP GET / 3.3 marked ≈. Keep raw integer latencies in cache/native APIs; never rescale stored values. Shared presentation owns numeric badges, bars and accessibility, selected-server statistics. Ordinary HTTP GET/HEAD/TCP/ICMP remain raw.
- [x] Add tests: `pingDisplayValue(990, "nimbo") == 300`, null/-1 unchanged, zero valid; `pingDisplayLabel(990,false,"nimbo") == "≈300 ms"`; TCP/HTTP remain990. Unknown protocol normalizes default nimbo.
- [x] Implement pure nullable display transform with `roundToInt()` and format helper in NimboPingPresentation.kt; supply protocol via CompositionLocal and use it for signal levels and spoken estimate. Use same formatter for stats.
- [x] Run `./gradlew.bat :shared:desktopTest --tests '*NimboPingPresentationTest'`, then full shared tests/release compile after Android readiness fix freeze.
- [x] Android worker fixes reproduced cold leastPing readiness within original deadline (no strategy/direct fallback changes); test delayed observation, failure and cancellation.
- [ ] Desktop/Swift independently audit non-shared renderers; new builds replace previous artifacts only after review.
Screenshots supplied: reserve/XHTTP unavailable in BOTH apps; not proof of Nimbo-only missing reply. gRPC333 vs1387 raw, SS260 vs955, Trojan281 vs1089, WS336 vs1151, HY301 vs1624, Sweden152 vs1476. Scaling cannot guarantee equal network measurements.
