# Desktop Auto Route Evidence Implementation Plan

> **For agentic workers:** Execute the checked tasks inline in the canonical checkout. User authorization overrides the skill's commit/worktree/handoff steps: no commits, pushes, deletions, mirroring, or worktrees. Full Cargo compilation belongs to the parent.

**Goal:** Rank Auto candidates using fresh, verified protected-route evidence and reject obsolete completions without changing the transport or health thresholds.

**Architecture:** Add a dependency-free evidence policy beneath auto_route, feed it only from authenticated outbound-pinned HTTP/isolated Nimbo probes, and store samples only in RuntimeState. Context includes connection intent, ping generation and current PingRoute session; SHA256 configuration identity covers protocol/credentials, effective diagnostic transport and core preference; UI metadata and persisted latency are excluded. No reliable network identity is exposed to these consumers: success lifetime is deliberately only 30 seconds, and every attempted Auto connection must still pass the existing four-target protected HTTPS verification. Network changes without a session/intent signal remain undetectable within that short window.

**Tech Stack:** Rust, Instant, SHA256, existing Tokio/Tauri probe producers; standalone rustc tests.

---

### Task 1: Regression policy and backups

**Files:** Modify `apps/ui/src-tauri/src/auto_route.rs`, `apps/ui/src-tauri/src/commands.rs`, `apps/ui/src-tauri/src/state.rs`; create `apps/ui/src-tauri/src/auto_route/evidence.rs` and `apps/ui/src-tauri/tests/auto_route_evidence_standalone.rs`.

- [x] Save original bytes and SHA256 under primary `.codex-tmp/auto-crossplatform-20261015/desktop/before`; register new paths with null beforeHash.
- [x] Add executable regressions for expiry, future timestamps, stale success versus untested, failure cooldown, configuration identity and operation/session replacement. Core assertions:
```rust
assert_eq!(sample.rank(&scope, &config, start + Duration::from_secs(30)), None);
assert_eq!(sample.rank(&scope, &config, start - Duration::from_secs(1)), None);
assert_eq!(sample.rank(&other_scope, &config, start), None);
assert_eq!(sample.rank(&scope, &[2; 32], start), None);
```
- [x] Run `rustc --edition=2021 --test apps/ui/src-tauri/tests/auto_route_evidence_standalone.rs -o <desktop-artifacts>/evidence-red.exe` and confirm the test-first missing-policy failure.

### Task 2: Bounded in-memory evidence and producer guards

- [x] Implement `Sample<S: PartialEq>` with fields `context: S`, `config: [u8;32]`, `at: Instant`, `latency_ms: Option<u64>`. Reject context/config mismatch and future timestamps with `now.checked_duration_since(self.at)?`. Success ranks `(0, latency_ms)` only below 30 seconds; failure ranks `(2, 0)` only below five minutes; unknown ranks `(1, 0)`.
- [x] Add runtime-only `HashMap<String, Sample<ProbeContext>>`. `ProbeContext` holds intent, ping generation, connected flag and optional PingRoute; it is never serialized or logged.
- [x] Hash serialized protocol/credentials plus effective diagnostic transport template and preferred core; capture the same identity on runtime startup before AWG/Naive local-hop preparation. Expose only this narrow helper and ping generation to Auto.
- [x] In `measure_server_latency`, require connection intent equality for isolated Nimbo checks as well as HTTP checks, validate config for both, and reject stale completions before persisting any result. Record evidence only for Nimbo/HTTP probes whose context/config still match; raw TCP/ICMP never produce route evidence.

### Task 3: Auto integration and verification

- [x] Replace persisted ping ranking with the runtime sample rank, stable subscription order for unknown candidates, and existing monitor cooldown ahead of latency. Treat the UI-selected ID as a subscription hint (inspection showed it is chosen from UI pings); keep an already-connected route first for verification; capture initial ordering under the operation lock using the immediately preceding intent only if the session remains unchanged. Remove unconditional preference for a disconnected previous node.
- [x] Keep three failures, 90-second dwell, maximum four attempts and authenticated four-target verification. Add the missing intent check immediately after acquiring the initial Auto operation lock; use full context/config validation at active-probe completion. A superseded completion must not count as a route failure or authorize teardown.
- [x] Make local failure cooldown config-aware and reset it when Auto intent/subscription changes. Use checked duration comparisons.
- [x] Add in-module integration regressions for raw ping exclusion and same-ID config changes. Run standalone policy tests with rustc, rustfmt only owned files and `git diff --check`; parent runs full Cargo checks.
- [x] Update the manifest afterHash entries from final bytes and independently verify backups. Report exact changed paths, test results and lack of live VPN/network-change testing. No claim that unknown network equivalence has been solved.


### Follow-up inspection and final validation

- [x] Re-rank remaining candidates after every attempted start so old-session priority cannot survive a changed session or elapsed TTL.
- [x] Admit Linux helper-owned TUN sessions to the authenticated HTTP verification path. Ownership itself is not a success signal. The pure ownership predicate has a standalone regression.
- [x] Bound the runtime cache at 256 entries; expire five-minute-old entries on insertion, then evict oldest timestamp with server-ID lexical tie breaking. Updating an existing entry does not evict another. Regression covers cap, tie-breaking, replacement and expiry.
- [x] Add four integration tests in `auto_route.rs`: raw-ping exclusion; fresh evidence versus cooldown/expiry; identity ignoring ping/UI while tracking credentials/port; same-ID replacement rejecting old completion/cooldown.
- [x] Standalone rustc suite: 8 passed, 0 failed. Both test-first stages failed on the missing policy/functions before implementation. `rustfmt --check` and scoped `git diff --check` pass. Parent owns Cargo tests/compilation; its earlier missing-argument errors were observed mid-edit, not a baseline failure.

**Limitations:** No reliable network identity or unconditional network-change event is available to this producer/consumer path. No SSID, adapter type, gateway, address, or network digest is collected or persisted. Unobserved changes within the 30-second success window remain possible; every attempted Auto connection still requires protected live verification. No live VPN/TUN test was run here. Cargo integration tests are added but left to the parent build. A live session whose configuration no longer matches its startup identity yields an invalidated observation, not a false success/failure; it requires a matching reconnect before supplying evidence. UI launch gating still depends on its existing ping workflow and is outside this patch.
