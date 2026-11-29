# Mihomo product support implementation plan

> **For agentic workers:** Implement these tasks in order and keep a working, testable build after each task. This project has no Git metadata in the current checkout, so save before-edit copies and source hashes rather than committing.

**Goal:** Connect ordinary Mihomo subscriptions in Nimbo on Android and iOS, including their native proxy protocols, selectors, automatic groups, providers, rules and DNS, with the app's VPN lifecycle and UI.

**Architecture:** Store the exact YAML and display its declared graph without translating it into Xray share links. Keep the platform TUN owner separate from the native core. Every mobile egress socket must be protected or bound before connection, every background task must be canceled and joined on stop, and unsupported settings must fail before a live VPN is replaced. Use the pinned Mihomo core as the data plane; do not reimplement its routing rules in Kotlin/Swift.

**Tech Stack:** Go 1.27.1, pinned Mihomo v1.19.31 in the LibXray archive, Android VpnService/Compose, iOS Network Extension/Swift, gVisor and Gradle/Go host tests.

## Work map

- `tools/native/mihomo-core/mobile.go`, `mobile_session.go`, `mobile_dns.go`, `mobile_tun_android.go`: Android admission, traffic handling, DNS, and owned TUN.
- `tools/native/mihomo-core/providers.go`, `runtime.go`: provider scheduling, session cancellation and native readiness.
- `app/src/main/java/com/danila/nimbo/mihomo/*`: exact YAML import, URL subscriptions, native response and selection storage.
- `app/src/main/java/com/danila/nimbo/vpn/MihomoManager.kt`, `MyVpnService.kt`: Android VPN ownership and recovery.
- `app/src/main/java/com/danila/nimbo/ui/screens/MihomoProfilesScreen.kt`: groups, providers, subscriptions, errors and connection state.
- `iosApp/PacketTunnel/*`, `iosApp/Nimbo/*`, `iosApp/GoBridge/*`: iOS TUN ownership, native bridge, core selection and profile UI.
- `scripts/ci/build-libxray-mihomo-android.ps1`, iOS bridge build scripts: reproducible native libraries.

## Task 1 — Admit and display any exact YAML without misrepresenting connection support

- [ ] In `MihomoProfiles.importProfile`, keep `inspect(yaml)` and exact source checks; defer `preflightAndroid(yaml)` to connect admission. This lets users inspect existing YAML while the mobile adapter is extended. The UI must show whether Android admission passes.
- [ ] Add a regression test: a valid Mihomo Reality/url-test document stores exactly, remains visible, and fails Android connection admission with a safe code until support lands.
- [ ] Rebuild Android JVM tests and inspect the subscription list.

## Task 2 — Mobile proxy transport coverage

- [ ] Map every supported upstream proxy option through `policy.go` and `mobile.go`. Audit each transport's dial path for Android socket protection, including UDP/QUIC and pooled sessions; provide a deny-protector test for each family.
- [ ] Admit one transport family only after native construction, egress protection, cancellation and stop/restart tests pass. Test the same family in inline and fetched provider rows.
- [ ] Update capability DTO and UI from test evidence, not from a protocol name alone.

## Task 3 — Native routing, automatic groups, providers and DNS

- [ ] Replace the Android-only `GLOBAL` forwarding in `mobile_session.go` with session-owned dispatch through the pinned Mihomo rule engine. Verify TCP and UDP dispatch, no process-global detached queue, and fail-closed behavior for unmatched rules.
- [ ] Add lifecycle-owned health checks and automatic provider refresh for `url-test`, `fallback`, `load-balance`, and providers. Stop must wait for tasks and sockets before closing the borrowed TUN.
- [ ] Support Mihomo DNS modes and IPv6 only after Android builder and native stack use the same address, routes and DNS plan. Add packet tests for DNS A/AAAA, IPv6, and network handoff.

## Task 4 — Android subscription and product integration

- [ ] Import and refresh YAML by URL with bounded downloads, explicit redirect policy, and atomic replacement that preserves last valid source on error.
- [ ] Render declared/active providers and groups as the subscription hierarchy; preserve manual group selections across reconnects; show automatic groups' current node without treating them as a selectable Nimbo server.
- [ ] Integrate counters, background recovery, notification and Quick Settings tile with the active Mihomo session.

## Task 5 — iOS VPN integration

- [ ] Implement the trusted borrowed packet-flow bridge and scoped socket protection in `iosApp/PacketTunnel`; keep the packet-flow ownership with Network Extension and join tasks before completion handlers.
- [ ] Enable Mihomo in `NimboCoreSelection.swift` only after native readiness/status are connected to the extension; show exact YAML graph and provider/group controls in the iOS app.
- [ ] Build and exercise extension tests on macOS/iPhone. Windows cannot validate an iOS Network Extension artifact.

## Task 6 — Release gates

- [ ] Run Go host and Android integration tests, recompile the merged AAR, verify the single Go runtime and all ABIs, then build/sign a new APK.
- [ ] Run real Android and iOS VPN tests for connectivity, DNS, handoff, sleep/recovery and protected socket behavior with representative YAML profiles. User authorization excludes installing APK on the connected Pixel in this workspace.
- [ ] Update scope documentation and report remaining unsupported YAML features accurately.
