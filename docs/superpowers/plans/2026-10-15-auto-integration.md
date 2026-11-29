# Cross-platform Auto Selection Integration Plan

> **For agentic workers:** Use the available multi-agent tools task-by-task; superpowers execution sub-skills are not installed. Two platform workers have disjoint source ownership. Parent owns this integration plan, CI gates, review, baseline comparison and mirror verification. No commits or release uploads.

**Goal:** Improve iOS and desktop candidate selection without mistaking stale/raw pings for a usable VPN route.

**Architecture:** Platform workers add conservative evidence lifecycle and ranking in existing selection authorities. Preserve route-only validation, cancellation, cooldown and healthy-route behavior. iOS runtime Xray leastPing is distinct from staged candidate ordering; do not claim runtime hysteresis from a staging change.

**Tech Stack:** Swift policy/source contracts, Rust, Python unittest, GitHub Actions macOS gates.

## Boundaries
- Desktop worker owns Rust auto_route and necessary narrow helpers/tests; separate plan `2026-10-15-auto-desktop.md`.
- iOS worker owns ping evidence/staging/helpers and pure Swift tests; separate plan `2026-10-15-auto-ios.md`.
- Parent owns `.github/workflows/ci.yml`, `.github/workflows/build-ios-unsigned.yml`, `tools/release/test_auto_selection_gates.py`, and this plan.
- No DNS, transport, subscription fetching, native binaries, APK/IPA replacement or broad cleanup changes.

## Tasks
- [x] Save initial repository status, iOS source hashes and complete source-contract baseline. Baseline: 147 tests, 6 failures and 6 errors; keep named failures in primary scratch `ios-baseline.json`.
- [x] Save byte-identical before copies and hashes of both CI workflows in primary scratch `auto-crossplatform-20261015/integration/before`.
- [x] Add failing YAML gate tests checking actual step commands, not comments. Every macOS validation/package path must run `python3 iosApp/Tests/test_auto_selection_contracts.py --swift` before packaging.

```python
self.assertIn("python3 iosApp/Tests/test_auto_selection_contracts.py --swift", commands)
self.assertLess(gate_index, build_index)
```

- [x] Run `python tools/release/test_auto_selection_gates.py` and retain expected failing baseline.
- [x] Add named gate steps to `ios_session_contracts`, `ping_checks`, and `build`. Use existing macOS runners and Python; no new service or dependency installation.

```yaml
      - name: Verify network-scoped auto selection evidence
        run: python3 iosApp/Tests/test_auto_selection_contracts.py --swift
```

- [x] Re-run gate tests (PASS). Validate workflow YAML using existing PyYAML.
- [x] Review worker patches for stale generation callbacks, restart cache scope, config identity, truthful route provenance, bounded data and no healthy-route churn. Request corrections before mirroring.
- [x] Run focused production Rust tests and `cargo check -p nimbo-ui --lib --offline -j2`. Run iOS contracts and compare named baseline failures; execute Swift only if an actual compiler is available.
- [x] Verify scoped diffs and original protected files. Mirror only listed changed files when primary current hash matches recorded before hash (or already equals after hash); otherwise stop for conflict.
- [x] Rehash each mirror, record tests and platform limitations. Keep full application/device verification separate from source contracts. Report remaining iOS runtime selector differences explicitly.

## Verification results

- Actual production `cargo test -p nimbo-ui --lib auto_route --offline -j2`: 10 passed. Additional compiled production tests: 11 latency and 14 diagnostic passed; 3 explicitly ignored native-CLI/child fixture cases were not claimed as passes. Standalone evidence policy: 8 passed.
- `cargo check -p nimbo-ui --lib --offline -j2`: passed. The initial concurrently-running Cargo invocation saw incomplete agent edits; it was not a baseline result and is superseded by the final passing run.
- iOS focused source contracts: 9 auto + 20 ping passed. Whole iOS source suite: 156 tests, same 12 historical failures/errors as the 147-test starting baseline, zero new failures. This suite is not fully green.
- CI wiring tests: 3 passed (initial red had 3 failures). macOS CI and both IPA/ping-only paths now execute the new Swift policy test runner. No workflow was dispatched and no cloud verification is claimed.
- No local Swift/Xcode executable. Optional tree-sitter syntax check was unavailable because the Python package is not installed; no syntax/typecheck claim is made. Real Swift fixtures and actual signed-device tests remain required.
- iOS changes improve candidate membership and fallback order; existing extension Xray leastPing remains unchanged. Healthy-route stickiness/hysteresis on iOS is still separate work. Desktop keeps its existing three-failure/90-second dwell, uses short-lived evidence, and cannot observe all network changes within the 30-second window; every candidate still needs a live protected-route request.
- DNS, transport/core binaries, Android runtime, public release assets and network settings were not changed.

## Mirror verification

22 files mirrored to the primary workspace and byte-verified. One pre-existing primary-only stale test assertion was reproduced failing before the mirror, backed up, and reconciled to the existing production run-ID/cancellation behavior. RootView/shared controller and native diagnostic dependencies were already identical. After mirroring, primary auto contracts (9), ping contracts (20) and CI gates (3) pass. All 18 initially dirty tracked production files outside this change were preserved byte-for-byte. No deletion, commit, push, new package or beta upload occurred.
