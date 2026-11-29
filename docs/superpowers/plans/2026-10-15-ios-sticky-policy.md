# iOS Sticky Policy Implementation Plan

> Execute these steps inline in the authorized policy scope. The writing-plans skill's optional execution handoff and commit steps are superseded by the user's request to implement now without commits, pushes, deletions, or mirroring.

**Goal:** Implement a race-safe, per-core sticky Xray route policy using only Go's standard library.

**Architecture:** A zero-value policy owns a mutex, current tag, selection time, observation high-water mark, consecutive failure count, clock high-water mark, and departure cooldowns. The parent owns the GetObservation adapter, patch installation, and integration tests; the adapter filters nil observations and passes Unix seconds.

**Tech Stack:** Go, standard library, direct file tests without Xray dependencies.

## Files and preservation

Only create `tools/native/xray-apple-sticky/policy.go`, `tools/native/xray-apple-sticky/policy_test.go`, and this plan in the canonical checkout. Save existing bytes and SHA256 (or explicit absence) before writing, and final hashes afterward, under primary `.codex-tmp/ios-sticky-20261015/policy/before`. Use explicit UTF-8. Preserve all unrelated dirty edits.

## Interface

```go
type nimboStickySample struct {
    Tag string
    Alive bool
    Delay int64
    LastTryTime int64 // Unix seconds
}

func (s *nimboStickyPolicy) pick(candidates []string, samples []nimboStickySample, now time.Time) string
```

The policy must be allocated per core instance and must not be copied after use. Empty initial selection delegates to the parent's existing same-proxy fallback. Empty tags are ignored.

## Tasks

- [x] Save the pre-edit manifest and original bytes for any existing scope files.
- [x] Create behavior and concurrency tests before implementation. Cover initial verified best and candidate-order ties; healthy retention under latency oscillation; three distinct failures and minimum 90-second dwell; repeated/out-of-order observations; success reset; unknown/no-alternate retention; five-minute cooldown; removal/re-addition and metadata pruning; invalid delays, foreign/duplicate tags, timestamp conflicts; 75-second freshness boundaries; clock rollback/future observations; and separate core instances.
- [x] Run `go test tools/native/xray-apple-sticky/policy_test.go` and record the expected missing-policy compilation failure.
- [x] Implement policy state and mutex in `policy.go`. Ignore empty/foreign tags. For each candidate, inspect the newest positive timestamp; conflicting samples at that timestamp make the observation unknown, rather than falling back to older healthy data. Accept observation age from zero through 75 seconds inclusive; alive requires nonnegative delay. Only strictly increasing fresh observation timestamps update failure evidence. A fresh success resets failures; unknown data neither counts as failure nor supplies health.
- [x] Select the lowest-delay verified live candidate initially, preserving candidate order on ties. Keep a healthy current candidate regardless of other latency. Permit failover only with fresh failed current evidence, three distinct failures, elapsed dwell of at least 90 seconds, and a fresh live alternative outside cooldown. If no alternate exists, keep current. Start a five-minute cooldown only when actually departing a failed current node. Reset selection evidence if current is removed, then choose verified best. Prune cooldown metadata to the current candidate set and unexpired entries; do not truncate candidate membership.
- [x] Prevent backward time from changing selection or accumulating evidence. Keep a high-water clock until time catches up; removed candidates may still be cleared safely. Compare dwell/cooldown with `time.Time`, preserving monotonic readings when available.
- [x] Run `gofmt -w tools/native/xray-apple-sticky/policy.go tools/native/xray-apple-sticky/policy_test.go`, then `go test -count=1 tools/native/xray-apple-sticky/policy.go tools/native/xray-apple-sticky/policy_test.go` and `go vet tools/native/xray-apple-sticky/policy.go tools/native/xray-apple-sticky/policy_test.go`.
- [x] Enable a local C compiler for `go test -race -count=1 tools/native/xray-apple-sticky/policy.go tools/native/xray-apple-sticky/policy_test.go`; record any platform/compiler limitation accurately. No dependency or transport changes.
- [x] Review scope, record verification results and after SHA256 manifest, and deliver interface plus exact paths. Do not install native patches, edit adapters, Swift or workflows, or commit/push/release.

## Representative expected trace

```text
t=0:   A alive 50ms, B alive 80ms -> A
t=80:  A failed (probe t=80), B alive -> A
t=85:  A failed (probe t=85), B alive -> A
t=89:  A failed (probe t=89), B alive -> A (dwell)
t=90:  same fresh failure, B alive -> B (A cooldown until t=390)
t=180: B has three fresh failures, A alive -> B (A cooldown)
t=390: B fresh failure, A alive -> A
```

Probe timestamps in this trace are Unix seconds at a positive epoch plus the indicated offset.

## Verification results (2026-10-15)

- Test-first run failed with undefined `nimboStickySample` and `nimboStickyPolicy`, as expected before implementation.
- Direct file tests passed; all 13 top-level behavior/concurrency tests use the `TestNimboSticky` prefix for the parent CI filter.
- `go vet` passed. `go test -cover -count=1 -run '^TestNimboSticky' tools/native/xray-apple-sticky/policy.go tools/native/xray-apple-sticky/policy_test.go` passed with 100.0% statement coverage.
- Local race test passed on Go 1.27.0 windows/amd64 using process-local `CGO_ENABLED=1`, `CC=clang`, and LLVM's bin directory prepended to PATH. The same direct-file command with `-race -count=1 -run '^TestNimboSticky'` completed successfully. Clang emitted an `_errno` LNK4217 warning; there were no race reports.
- State is zero-value usable and per instance; the parent adapter must allocate a policy for each core and pass copied samples. `LastTryTime` is Unix seconds. An initial empty result invokes the adapter's existing same-proxy fallback.
- All three scope files were absent initially, recorded explicitly in `before-manifest.json`; therefore there were no original bytes to copy. Final hashes are in `after-manifest.json` alongside that manifest under primary `.codex-tmp/ios-sticky-20261015/policy/before`.
- Native integration and Xray patch installation remain the parent's responsibility. No adapter, native patch script, Swift, workflow, DNS, or transport files were modified in this scope. No commits, pushes, releases, deletions, or mirroring were performed.