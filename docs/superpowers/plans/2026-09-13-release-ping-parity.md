# Stable 1.2.0 ping parity implementation plan

> **For agentic workers:** Execute the owned tasks below in parallel as already authorized. Unavailable optional execution skills are not required to proceed.

**Goal:** Retain the existing 1.2.0 interface while adding real Nimbo Ping and complete ping controls across mobile and desktop.

**Architecture:** Keep each platform's native network implementation. Add a distinct persisted Nimbo mode without renumbering old settings; it performs HTTP GET only over a verified VPN route and must fail closed. Display state is presentation-only and must distinguish missing, failed and running probes from successful zero milliseconds.

**Tech Stack:** Kotlin Compose Multiplatform, Android Kotlin, iOS Swift/Network, desktop React/Rust.

## Ownership and release constraints
- Main: shared/src common/ios Kotlin, integration, release notes and gates.
- Android worker: app/ and artifacts/android/ping-1.2.0; preserve protocol IDs0–4 and append5.
- iOS worker: iosApp/ and artifacts/ios/ping-1.2.0; preserve legacy `http` as HEAD.
- Desktop worker: desktop apps/ui + necessary crates and its ping-parity report.
- No redesign, signing changes, publication or stale asset reuse. Android user rebuilds after source verification.

## Main shared component tasks
- [ ] Add failing shared tests in NimboPingPresentationTest.kt covering `normalizePingProtocol("http") == "http_head"`, invalid values falling back to `tcp`, display validation, bar boundaries and missing/running/failed values.
- [ ] Run `./gradlew.bat :shared:desktopTest --tests '*NimboPingPresentationTest*'`; expect unresolved helpers before implementation.
- [ ] Add NimboPingPresentation.kt with pure normalization helpers, signal classification, and themed accessible NimboPingBadge. Use `when (value) { "http" -> "http_head"; "nimbo", "tcp", "http_get", "http_head", "icmp" -> value; else -> "tcp" }` for protocol normalization.
- [ ] Add `val pingDisplay: String = "numeric"` to NimboUiState; provide it via a composition local in NimboAppShell. Replace only latency pills on home/server rows, preserving layout and existing theme.
- [ ] Expand LatencyPage options to nimbo/tcp/http_get/http_head/icmp and display numeric/bars/both/dots. Preserve custom URL input and add 10-second timeout. Document Nimbo's active-route constraint inside settings rather than cluttering home.
- [ ] Persist validated display/protocol/timeouts in IosComposeController's applyPingChange and initial hydration. Invalid timeout falls back to3000; valid values clamp1000..10000. Preserve legacy http on read via normalization.
- [ ] Run shared desktop tests, inspect changes for selected-state and in-progress handling.

## Worker acceptance tests
- [ ] Each worker writes its concrete implementation plan before source changes and reports changed paths/tests.
- [ ] Nimbo GET must not issue a direct request when disconnected, downgrade TLS checks, follow redirect silently, or attribute one active-route sample to every subscription node.
- [ ] TCP and ICMP remain distinguishable; unsupported permission/transport reports failure, never a disguised TCP success.
- [ ] Validate URL, timeout, saved-setting migration; keep numeric/bars/both/dots consistent with actual success state.
- [ ] Test cancellation/deadlines and reject stale results after connection changes.

## Integration
- [ ] Review worker diffs and route limitations, run shared/Android/desktop tests and Swift source contracts.
- [ ] Sync only verified allowlisted sources into .codex-tmp/release-1.2.0; inspect staged diff and version gate.
- [ ] Update release notes from actual verified functionality, not screenshots or planned behavior.
- [ ] Rebuild desktop/iOS from final source; request user's new signed APK files. Publish only after all final artifact gates pass.
