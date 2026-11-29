# Conservative Auto Selection Implementation Plan

> Execute inline in the authorized canonical checkout. No commits, mirrors, Gradle, or large Cargo builds. Other agents own UI, settings, diagnostics, and startup.

**Goal:** Prevent known failed or stale Android candidates from outranking untested routes, while preserving working connections.

**Architecture:** In restricted mode, cached fresh successes and untested candidates share the top viability bucket; bypass priority comes next, followed by evidence rank and raw latency. Unrestricted ordering still prefers fresh successes. Stale and failed evidence remain below viable candidates. Keep health probes, dwell thresholds, cooldowns, DNS, transports, and connection lifecycle unchanged.

**Tech Stack:** Kotlin policy and JUnit; direct Kotlin compiler from the local cache for focused checks.

## Tasks

- [x] Inspect Android AutoSelectionPolicy, VerifiedLatencyStore, ConnectionAttemptPolicy and service callers; desktop auto_route, ping persistence and on-demand network observation; iOS staging, ping policy, network monitor and Xray observatory.
- [x] Save byte-identical copies and SHA-256 hashes of both existing edited files in primary `.codex-tmp/smart-auto-20261015/before`, with `manifest.json` alongside it.
- [x] Add regressions to `app/src/test/java/com/danila/nimbo/vpn/AutoSelectionPolicyTest.kt`: restricted failure versus unknown, stale/future/invalid observations, exact expiry boundary, deterministic ties, preferred failed/stale candidate, cooldown, and healthy preference. The review below replaces the initial cross-network-unsafe regular-success-before-bypass expectation.
- [x] Run the tests against the original policy and record the expected failures.
- [x] Classify fresh valid verification as 0, absent as 1, stale as 2, fresh failure/invalid latency as 3. Only reuse recorded latency for fresh successes. In stableOrder, group fresh success and absent evidence together to retain remembered-route preference, but place stale/failed evidence behind both. Keep avoided and cooling routes last. Inject wall-clock verification time separately from monotonic cooldown time.
- [x] Re-run focused JUnit tests using real Server, ConnectionAttemptPolicy and policy sources, with only Android persistence replaced by an in-memory fixture; review the diff and backup manifest.

## Cross-platform findings and deferred design

Android verified entries carry latency, success and wall-clock time, but no network identity. The service tracks underlying network handles for handoff; VerifiedLatencyStore does not scope entries to those handles. This patch cannot claim current-network verification. Raw Server.ping remains an ordering hint for candidates with no verified entry, never proof of tunnel usability. Actual selection still requires the protected-route request. A healthy route remains selected because failover still requires three failures and 90 seconds of dwell.

Restricted ranking must therefore retain untested bypass candidates ahead of cached regular successes, including before a caller caps the pool. Within the same bypass class, fresh success precedes untested. stableOrder does not receive a network generation or a restricted flag: its caller-supplied preferredKey remains an explicit stickiness hint, not current-network proof. Without a preferred key it preserves the restricted ranking; with a viable preferred key it may still move a regular route ahead of a bypass. Changing that existing preference/handoff contract requires reliable current-session/network context at the caller and is outside this bounded policy fix. Cached stale or failed evidence never gains that preference over viable candidates.

Desktop auto_route verifies the active route through its authenticated, outbound-pinned diagnostic proxy, tracks per-session failures, and requires three failures plus 90 seconds of dwell. Its persisted server_pings map has only u64 values: no timestamp, network identity or probe-mode provenance. Failure removes a ping value, making it indistinguishable from an untested candidate. Cooldown expiry can expose an old ping again. The on-demand Network/Link observations describe transport and optional SSID, not a durable latency-scope identity. No desktop runtime change is made in this bounded patch.

iOS NimboStagingPayload caps its pool at 16 and reads a bare server-ID-to-Int cache. NimboPingNetworkMonitor triggers cache clearing on observed path/interface changes, but does not persist an observation timestamp or provenance with the cache. The first path event establishes a baseline. The extension uses Xray leastPing with a 90-second concurrent observatory; Android/desktop sticky selection and failure hysteresis do not exist in this staging policy. No iOS runtime change is made, and this patch does not claim to prevent iOS switches for tiny latency differences.

Safe follow-up: add a measurement envelope containing immutable route identity, verified proxy provenance, observation time, and local network generation. Legacy entries without metadata remain unverified. Capture the generation before probing and discard completions from a changed network/session. Keep direct TCP/ICMP as hints only. Make selection authority retain a healthy current route and fail over only after consecutive protected-route failures and minimum dwell; implement iOS behavior at the extension selection authority rather than pretending a staged top-16 list controls runtime hysteresis. Test network handoff, restart without history, cancellation, changed credentials, expiry, and recovery before rollout.

## Verification commands and limits

The primary scratch directory will contain a standalone `run-policy-tests.py` runner and logs. It compiles the actual checked-in policy and JUnit tests using cached jars, without Gradle. Android persistence is represented by an empty in-memory store; instrumentation, live VPN behavior and full application builds are outside that runner.

Parent Android agent can additionally run its normal Gradle unit-test task filtered to `com.danila.nimbo.vpn.AutoSelectionPolicyTest`. Desktop and iOS integration validation is deferred with their implementation. No network history is fabricated and no telemetry schema is added.

## Initial validation (superseded by review correction)

Original policy: 18 tests, 6 expected regression failures. Updated policy: 21 tests passed. The direct runner uses cached Kotlin 2.0.21, JDK 17, JUnit 4.13.2, the actual Server and policy sources, and verbatim pure helper extraction. No Gradle or Cargo was invoked. Scoped git diff --check and both backup SHA-256 checks passed. Full applications and live network behavior were not tested.

## Review correction: unscoped cached success

- [x] Save review baselines of policy, tests, plan, runner, result and manifest under primary `before/review1`; append their SHA-256 records without replacing the original backups.
- [x] Replace the restricted success-before-bypass regression with bypass-before-unscoped-success; assert unrestricted success-first separately. Cover capped pools, evidence priority within a bypass class, stable ordering without preference and explicit remembered-route semantics.
- [x] Run updated tests against `before/review1/canonical` policy using `python C:/Users/Danila/AndroidStudioProjects/Nimbo/.codex-tmp/smart-auto-20261015/run-policy-tests.py --review-before` and retain review-red logs.
- [x] Change order's sort key to `(restricted ? max(rank - 1, 0) : rank, bypassHint, rank, latency)`; document the unscoped cache and unchanged explicit preference contract.
- [x] Run the same focused suite against the updated policy, verify backup hashes and scoped diff, update result/plan. Parent owns the real Gradle run.

## Review validation

Updated suite against the saved pre-review policy: 25 tests, 3 expected failures (restricted ordering, capped pool, and stable ordering without preference). Updated policy: all 25 tests passed. Logs are retained in primary `.codex-tmp/smart-auto-20261015/review-red/tests.log` and `review-green/tests.log`. All 8 manifest backup records were rehashed successfully; scoped `git diff --check` passed. No Gradle or Cargo invocation. Parent will run the real Gradle suite. The explicit preferred-key exception and lack of current-network evidence remain documented limitations.
