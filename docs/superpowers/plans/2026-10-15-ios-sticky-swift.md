# iOS sticky automatic routing Swift implementation plan

> Execute inline in the canonical checkout. The user authorizes implementation and forbids commits, pushes, releases, deletions, mirroring, workflow edits, and native edits. Native patch installation, build guard, and real integration testing belong to the parent task.

**Goal:** Opt generated Nimbo automatic Xray routing into the parent's native sticky strategy with marker `nimbo-auto-sticky-v1` and 30-second observations.

**Architecture:** Keep JSON `leastPing` and fallback `proxy/0`. Swift only emits the opt-in; the patched native router owns runtime selection. Preserve native user configurations, legacy envelopes, single-node configurations, DNS, transports, settings, lifecycle, and previous generation-bound cache work.

**Tech Stack:** Swift JSON builder and fixtures; existing Python source-contract and Apple Swift harness.

## Scoped files and evidence

- Production: `iosApp/PacketTunnel/XrayConfiguration.swift`.
- Contracts: `iosApp/Tests/test_auto_selection_contracts.py`.
- Existing harness: `iosApp/Tests/test_ping_contracts.py`, `iosApp/Tests/PingPolicyTests.swift`, `iosApp/Tests/PingConfigurationStubs.swift`.
- New fixtures: `iosApp/Tests/AutoStickyConfigurationTests.swift`.
- Before bytes and hashes: primary `.codex-tmp/ios-sticky-20261015/swift/before/manifest.json`; absent files recorded explicitly. After hashes go in that same directory as `after-manifest.json`.

## Implementation and verification

- [x] Inspect `source.balanced`, staging envelope, imported native routing, existing harness, and dirty changes. Snapshot every touched file before editing, including dirty test helpers.
- [x] Add executable builder fixtures and source contracts first. Use an injectable converted JSON value in the existing test-only `LibXrayBridge` stub; preserve its default response. Link the fixture before `PingPolicyTests.swift` in `SOURCES` and call `try AutoStickyConfigurationTests.run()` in its main routine.
- [x] Check explicit automatic envelope (16 converted proxy nodes), single link and single native node, `balancer: false`, legacy envelope without Nimbo flag, ordinary raw multi-link input, native custom balancer/observatory, and native JSON containing incidental `shareLinks`. Compare DNS and stream settings structurally. Verify custom module/profile rules and proxy retargeting, ordered last catch-all, and no direct fallback.
- [x] Run `python iosApp/Tests/test_auto_selection_contracts.py` before production edits; new opt-in contracts should fail against the old builder.
- [x] In `configurationObject`, handle native `outbounds` before envelopes. Return `automatic: requested && links.count > 1 && explicitNimboFlag == true` alongside unchanged envelope balancing behavior. Raw/native configurations return `automatic: false`.
- [x] Pass `balancerTag: source.automatic ? automaticBalancerTag : balancerTag` through `normalizedRouting` and `retargeted`. Define `automaticBalancerTag = "nimbo-auto-sticky-v1"`; retain legacy `balancerTag = "balancer"`. Use `"probeInterval": automatic ? "30s" : "90s"` only inside generated observatory settings; retain `leastPing`, `proxy/0`, selector, probe URL, and concurrency.
- [x] Run `python iosApp/Tests/test_auto_selection_contracts.py`, `python iosApp/Tests/test_ping_contracts.py`, and `python iosApp/Tests/test_traffic_statistics_contracts.py`. Review the patch against saved before bytes and check whitespace.
- [x] Write and verify after hashes. Report source-check results separately from unexecuted Apple fixtures. On an Apple host the parent can run `python iosApp/Tests/test_ping_contracts.py --swift`; this compiles/runs the JSON fixtures with a bridge stub and does not prove native sticky behavior. Native integration and hardware tests remain separate parent-owned checks.

## Verification record

- New source contracts failed before the production edit on the absent marker and native-configuration precedence (2 expected failures).
- `python iosApp/Tests/test_auto_selection_contracts.py`: 11 passed.
- `python iosApp/Tests/test_ping_contracts.py`: 20 passed.
- `python iosApp/Tests/test_traffic_statistics_contracts.py`: 8 passed.
- Scoped `git diff --check`: passed. Saved before hashes verified; dirty helper changes preserved byte-for-byte apart from the two fixture-wiring insertions. Previous generation/cache contracts retained.
- Swift compiler/Xcode unavailable on this Windows host. Swift fixture compilation/execution, real patched-core integration, and hardware tests were NOT performed. The bridge fixtures validate builder output when run on Apple; they cannot prove runtime sticky behavior.
