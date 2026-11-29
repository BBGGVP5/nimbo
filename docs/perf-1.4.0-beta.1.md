# Performance — 1.4.0-beta.1 (Phase 4)

Machine and methodology are the same as `baseline.md` (Windows 11, 32 cores, same
commands). Every number below is a measured run, not an estimate. The subscription
fixture is the 50-node, 11,366-byte list encoded to 15,156 bytes of base64, exactly
as a panel delivers it; every parse must return all 50 nodes.

## Subscription parse

Command:

```powershell
pwsh -File tools/perf/bench-subscription-parse.ps1
```

### Harness fix first

The Phase 1 JVM numbers were not reproducible: the same code measured 1.854 ms
(baseline), then 3.229 ms, then 1.549 ms across runs, a spread far above the 15 %
limit. The cause was JIT warm-up: `WARMUP` was 20 iterations, so C2 was still
compiling the parser when the 100 measured samples started. Raising warm-up to 500
makes three consecutive clean runs agree within 2 %:

| Kotlin run (pre-optimization, WARMUP=500) | p50 ms | p95 ms |
|---|---|---|
| 1 | 1.341 | 1.710 |
| 2 | 1.371 | 1.685 |
| 3 | 1.367 | 1.760 |

That 1.367 ms p50 is the honest "before" for the optimization below.

### Result

| Implementation | Before p50 | After p50 | Delta | Before p95 | After p95 |
|---|---|---|---|---|---|
| Shared Kotlin (JVM) | 1.367 ms | 0.304 ms | **-77.8 %** | 1.710 ms | 0.535 ms |
| Rust `nimbo-subscription` | 0.405 ms | 0.397 ms | -2.0 % (noise) | 0.482 ms | 0.498 ms |

After runs: Kotlin 0.300 / 0.304 / 0.427 ms p50; Rust 0.397 / 0.382 / 0.409 ms p50.
The Kotlin gain survives the worst pairing (1.341 → 0.427, -68 %), well past the
20 % acceptance bar. Rust stays inside run-to-run noise and never regresses.

### What changed (shared Kotlin parser)

1. `parse` no longer throws a kotlinx exception for every non-JSON payload. It
   first checks the leading byte (`{`/`[`) and only then calls the JSON parser.
   A base64 panel response used to pay for two caught parser exceptions per
   refresh; stack-trace capture dominated the 1.37 ms.
2. The share-link regex only runs when the text contains `://`. A base64
   payload is 15 KB of alphabet with no scheme separator, so the full scan is
   skipped until after decoding (where it is needed).
3. `percentDecode` returns the input unchanged when it has no `%`/`+`, and
   otherwise writes into one `ByteArray` instead of an `ArrayList<Byte>` plus
   `char.toString().encodeToByteArray().toList()` per character.
4. `decodeBase64` writes into a pre-sized `ByteArray` instead of boxing every
   byte, and skips the whitespace filter when the input has none.
5. `parseQuery` walks `&` separators into a pre-sized `LinkedHashMap` instead of
   `split` + `mapNotNull` + `toMap` with intermediate pairs.

Output is byte-for-byte identical: the shared parser suite and the 50-node
assertion inside the benchmark pass, and no node is dropped.

### What changed (Rust parser)

`parse_aggregate` decodes a base64 aggregate once instead of decoding it in
`detect_format` and again in the match arm, and `detect_format` no longer builds
a joined copy of the whole body to check for plain links. Behaviour is unchanged
(all 97 crate tests pass); the win is small because decoding was never the
bottleneck.

## Android and iOS import path

- Android: the refresh runs inside `withContext(Dispatchers.IO)` in
  `MainViewModel` and `SubscriptionUpdateWorker`; no parsing happens on the main
  thread. The 50-node Kotlin parse at 0.3 ms is far below one frame even on a
  mid-range phone, and the refresh result is applied in one state update.
- iOS: the Swift subscription repository performs fetch/parse on a background
  queue and publishes once; the 1.3.0 fallback chain is unchanged. No iOS number
  is claimed here because no device/simulator exists on this machine.
- Desktop (Tauri, until the Rust rewrite lands): the command layer awaits the
  shared Rust path; phase 8 replaces the UI wholesale and is measured then.

## Desktop cold start and idle memory

Command:

```powershell
pwsh -File tools/perf/measure-desktop-startup.ps1 -Runs 5
```

| Run | Window visible (ms) | Working set after 60 s (MB) | Private bytes (MB) |
|---|---|---|---|
| 1 | 515.4 | 76.6 | 50.5 |
| 2 | 124.5 | 77.0 | 55.2 |
| 3 | 126.1 | 76.8 | 52.6 |
| 4 | 124.4 | 76.9 | 51.5 |
| 5 | 126.1 | 76.4 | 55.9 |
| **p50 / avg** | **126.1** | **76.7** | **53.1** |

Against the Phase 1 baseline (p50 124.5 ms, working set 79.2 MB, private 52.7 MB):
startup is unchanged within noise (+1.3 %), working set drops 3.2 %, private bytes
move +0.8 %. This run measures the installed Tauri build, which Phase 4 did not
touch; it is the no-regression gate before Phase 8 replaces it with egui. Run 1
again absorbs first-launch file-cache cost, exactly like baseline run 1.

## Suites after the change

All suites were re-run after the change on the same machine:

| Suite | Command | Result |
|---|---|---|
| Rust workspace | `cargo test --workspace --all-targets --exclude nimbo-installer` | all `test result: ok` (97 crate tests) |
| Rust lints | `cargo clippy --workspace --all-targets --exclude nimbo-installer -- -D warnings` | exit 0, no warnings |
| Rust format | `cargo fmt --all -- --check` | exit 0 |
| Shared + app JVM | `.\gradlew.bat :shared:desktopTest :app:testDebugUnitTest` | 165 + 682 tests, 0 failures |
| Android lint | `.\gradlew.bat :app:lintDebug` | 0 errors, 534 warnings, 86 hints |
| iOS contracts | `python -m unittest discover -p "test_*.py"` in `iosApp/Tests` | 179 tests OK |
| iOS tooling | `python -m unittest discover` in `scripts/ios` | 44 tests OK |
| Desktop UI | `npm --prefix apps/ui run build` / `test` | build OK, 150 tests pass |

The shared suite gained one regression test: base64-encoded JSON with leading
whitespace must still be recognised as a native Xray configuration.
