# iOS Native Sticky Auto Integration Plan

> **For agentic workers:** Use available multi-agent tools; superpowers execution skills are not installed. Parent owns pinned native staging/adapter/build gates. Policy and Swift workers own disjoint files. No commits or release uploads in this implementation stage.

**Goal:** Keep a healthy automatic Xray route inside the iOS extension instead of chasing small ping changes.

**Architecture:** Opt in only the generated balancer marker `nimbo-auto-sticky-v1` with selector `proxy/` and proxy-only fallback `proxy/0`. Add a pure Go policy and Xray adapter to a verified private copy of the pinned core. Clone observation snapshots under the observer mutex; repeated reads of one failure must never count as three failures. Existing ordinary leastPing, Android/desktop cores, transport and DNS are untouched by the sticky feature.

**Tech Stack:** Go 1.27, pinned Xray router/observatory, Python staging tests, Swift configuration fixtures, macOS CI.

## Files and ownership
- Policy worker: `tools/native/xray-apple-sticky/policy.go`, `policy_test.go`; own plan.
- Swift worker: `iosApp/PacketTunnel/XrayConfiguration.swift` and narrow existing/new configuration tests; own plan.
- Parent: `scripts/ci/prepare_xray_sticky.py`, `test_xray_sticky.py`, `prepare-xray-apple-tun.py`, `build-libxray-awg-apple.sh`; adapter and native snapshot tests under `tools/native/xray-apple-sticky`; `.github/workflows/ci.yml` and `build-ios-unsigned.yml` if needed for independent gate.

## Tasks
- [x] Read actual pinned core source; confirm leastPing selects per request, observer LastTryTime identifies samples, and current GetObservation returns mutable slice without locking.
- [x] Back up tracked files before edits under primary `.codex-tmp/ios-sticky-20261015/integration/before`.
- [x] Add failing staging contracts: unexpected source hashes rejected, exact balancer opt-in only, copied files bounded to expected targets, observation cloned under mutex. Preserve no-replace module cache policy.
- [x] Add adapter tests for generated vs ordinary balancer, absent/error observations, nil entries, fresh observation attribution; snapshot deep-copy/concurrent access tests.
- [x] Implement staged router strategy insertion:
```go
var strategy BalancingStrategy = &LeastPingStrategy{}
if br.Tag == "nimbo-auto-sticky-v1" && len(br.OutboundSelector) == 1 && br.OutboundSelector[0] == "proxy/" && br.FallbackTag == "proxy/0" {
    strategy = &nimboStickyStrategy{}
}
```
- [x] Implement adapter to copy typed observation fields into pure policy and call pick with time.Now; inherit feature injection, never expose new unauthenticated API or poll from UI.
- [x] Patch observer snapshot under statusLock:
```go
o.statusLock.Lock()
defer o.statusLock.Unlock()
return proto.Clone(&ObservationResult{Status: o.status}), nil
```
- [x] Add native `go test -race` router/observatory gates before building Apple archive. Record actual local tests separately from Mac/Xcode requirements.
- [x] Verify latest upstream core versions for new user request before finalizing pin hashes. Core-update worker is read-only until pin decisions are confirmed.
- [x] Stage only verified immutable module into new scratch path; run actual pinned router/observatory tests, policy race tests when compiler available, Python contracts and Swift source contracts. Do not mutate Go cache or host VPN.
- [x] Review failure counting, minimum dwell90s, cooldown300s, health evidence freshness75s and interval30s, no alternate/no proof handling and restart state isolation.
- [x] Mirror only owned changed files after before-hash validation; preserve all unrelated edits. Report source changes, native tests and unexecuted Apple/device tests separately. No beta readiness claim before rebuilt archive/IPA.

## Core update requested during implementation
- [x] Verify live upstream releases. Xray/LibXray target26.10.10; retain current Mihomo1.19.32, AWG3.1.20260828, Naive154 and Apple Cronet150 (different native channel).
- [x] Desktop worker: regenerate six official Xray archive/file checksum entries and validate staging.
- [x] Mobile worker: refresh LibXray source pin and shared Go module graph, preserve local combined adapters, rebuild custom Android AAR before changing artifact metadata.
- [x] Parent: replace superseded Darwin fd transformations with a fail-closed hash/lifecycle check of upstream26.10.10; retain reconnect regression before Apple slices. Update Apple source commit/hash and receipt version.
- [x] Run actual native tests against26.10.10 and review DNS/TLS changes; do not claim Apple binaries built on Windows.

## Follow-up version request
- [x] Release-version worker updates active Android/iOS/desktop version declarations to1.3.0-beta.2 with increasing platform build numbers. Preserve Beta1 historical release notes and live download links until Beta2 is actually published. No release publication is part of this version-only follow-up.

## Compatibility review
Xray26.10.10's bundled certificate roots are intentionally kept as the upstream default; existing explicit custom trust/disableSystemRoot options are not rewritten. Ordinary DNS IP/DoH configuration remains compatible; no DNS substitutions or certificate-check bypasses were added. Legacy advanced XDNS `finalMask` JSON uses a new upstream schema (`domains[].names`, `resolvers[].addrs`); Nimbo does not generate that transport, and no speculative broad rewrite of imported JSON was added. Real Windows CLI tests cover rejection of an untrusted TLS fixture and failed HTTP probes.

Verification: native router + observatory full upstream/Nimbo suites passed with `-race` on both Go1.27.0 and pinned1.27.1. Darwin arm64 TUN test binary crosscompiled; execution requires macOS. iOS source suite158 tests retains the same12 pre-existing failures/errors, no new failures. Focused31 Auto/ping source checks and8 staging guards pass. Actual Swift/device checks and IPA packaging remain unexecuted on Windows.

Final integration: source, version metadata, custom Android AAR and all six desktop Xray payloads mirrored to the primary workspace with SHA256 verification. A primary-only installer diagnostic message was preserved; only its required core version assertion was updated. Core/metadata validation rerun in primary. No APK, IPA, desktop installer, Git tag or release publication performed.
