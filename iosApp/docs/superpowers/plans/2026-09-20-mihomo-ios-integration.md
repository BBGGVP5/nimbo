# iOS Mihomo integration implementation plan

> Execute inline in the assigned iosApp scope. No commits, GoBridge edits or remote builds.

**Goal:** Preserve complete configurations through native storage/import/refresh/backup/sync, then connect actual mobile core ownership only against Pascal's real ABI and main's agreed shared schema.

**Architecture:** A versioned Keychain record keeps authoritative exact source independently of legacy server projections. Inspection comes from the actual native adapter, never a substitute YAML parser. Runtime ownership remains explicit and exclusive; unsupported mobile capability must fail rather than silently start Xray.

**Tech stack:** Swift 5, Foundation/CryptoKit/Security, existing one-Go archive and NetworkExtension; Python structural checks on Windows; executable Swift scenarios for the later Apple host.

## Storage/import slice
- [ ] Snapshot all non-build iosApp files and hashes before edits.
- [ ] Add a validated full-config record with source hash, core/format identity and separate group preferences; test exact Unicode/whitespace round trip, invalid version/hash, stale choices and oversize data.
- [ ] Add atomic single-record Keychain storage; ensure selected-server writes cannot erase full-config data, and deletion includes the new record.
- [ ] Preserve original local bytes in importer; repository inspect before commit, retain full source on refresh and skip legacy migration/projection for full-config profiles.
- [ ] Extend backup with an optional versioned full-config payload, validating before settings changes; restore local source without network overwrite.
- [ ] Agree additive sync/Compose DTO with main before wiring; enforce actual frame caps rather than silently omitting full configs.
- [ ] Run source tests and syntax checks; record inherited protection failures separately where authorized new scope supersedes frozen UI baselines.

## Runtime gate
- [ ] Read Pascal's landed C exports/mobile ownership/cancel/network schema; inspect source and agree it before invoking.
- [ ] Use the same archive and CGoFree contract; add typed invoke envelopes and bounded generation-safe IPC.
- [ ] Dispatch startup/status/stop/path/sleep/ping by engine owner, preserving Xray/AWG ABI and recovery. No simultaneous tunnel readers or placeholder mobile start.
- [ ] Wire main's actual shared core/groups callbacks and live state, then verify source contracts and report Apple compile/device tests separately.

No unsupported runtime is presented as available. Storage work is independently useful and does not imply completed mobile integration.
