# October 18 Core Refresh Implementation Plan

> **For agentic workers:** Execute the following bounded tasks in this session; preserve the dirty checkout and its index. The referenced superpowers executor subskills are not installed.

**Goal:** Update shipped VPN cores to the latest verified upstream release lines without losing Nimbo's combined-runtime patches.

**Architecture:** Freeze official release metadata and before-hashes before changing pins. Xray/LibXray move from 26.10.10 to 26.10.17; retain Mihomo, AWG and Naive pins if official release/tag checks confirm they are already current. Android uses the custom combined AAR; Apple keeps the one-Go-runtime build and existing launch-recovery fixes; desktop keeps archive and extracted-file digests.

**Tech Stack:** Go 1.27.2 for combined mobile / Go 1.27.1 for unchanged standalone Mihomo, Android NDK/gomobile, Swift/Xcode build scripts, Python release checks, GitHub release APIs.

---

### Task 1: Freeze upstream and local evidence
- [x] Save checkout HEAD, branch, index digest and status to `.codex-tmp/core-update-20261018/baseline.json`.
- [x] Save official release API responses for Xray, LibXray, Mihomo, NaiveProxy and Cronet.
- [x] Verify AWG tags and Cronet pinned commit against upstream; do not downgrade a newer pinned wrapper to an older release tag.
- [x] Record the new LibXray tag commit and SHA-256 of its downloaded codeload archive, then inspect its go.mod and API3 exports.

### Task 2: Desktop Xray update (disjoint worker)
**Files:** `apps/ui/src-tauri/xray-release.json`, `apps/ui/src-tauri/src/xray_release.rs`, `apps/ui/tests/xray_stage_test.py`, `tools/release/check-custom-payload.py`; mirrored canonical paths.
- [x] Download six pinned platform archives from official v26.10.17 assets into a fresh artifact directory; compare each archive against GitHub's SHA-256.
- [x] Hash xray/geoip/geosite within each verified archive and update the manifest with real extracted-file digests.
- [x] Update version-specific expectations, run `python apps/ui/tests/xray_stage_test.py`, and verify staging/version output for the host architecture without starting a VPN.

### Task 3: Combined mobile source and Android binary (parent)
**Files:** `iosApp/GoBridge/go.mod`, `go.sum`; `scripts/ci/build-libxray-awg-apple.sh`, `build-libxray-mihomo-android.ps1`, `build-unsigned-ios.sh`; `scripts/ci/test-libxray-cabi.py`, `test-libxray-mihomo-cabi.py`; `app/build.gradle.kts`, `app/src/main/assets/third_party/libxray.json`; `tools/release/check-libxray.py`; affected active export tests and notices.
- [x] Add a pin-coherence regression test expecting 26.10.17, execute it against the old sources and retain the failing result.
- [x] Update the actual upstream Xray module pin via pinned Go, review the module/sum diff rather than upgrading all transitive dependencies indiscriminately.
- [x] Update source commit, archive digest and version expectations consistently, retaining API3, memory policy, sticky routing, AWG/Mihomo/Naive bridges and ownership patches.
- [x] Run the custom Android builder with bounded parallelism and fresh immutable staging. Never install a stock AAR or write fabricated binary hashes.
- [x] Verify all four ABI libraries, Java ABI compatibility and 16 KiB load alignment. Only promote a successful binary, with its actual hashes and compiled-module license inventory.

### Task 4: Verification and scope handoff
- [x] Run release pin checks, custom AAR verifier, affected Python tests and combined Go bridge tests.
- [x] Check Apple source contracts and patch compatibility; state explicitly whether Apple archives were actually rebuilt, not merely repinned.
- [x] Mirror only reviewed changed files after before-byte comparison. Recheck original HEAD/index and protected iOS launch/WFP files.
- [x] Record updated/current versions, successful tests and remaining build/device limitations. Do not publish or replace the public beta in this task.

## Verified result and bounded limitations

- Official latest release/tag evidence saved under `.codex-tmp/core-update-20261018/`; only Xray/LibXray required an update. Xray 26.10.17 remains labelled prerelease upstream, matching the existing Xray release channel. Mihomo stable 1.19.32 is retained instead of the rolling Alpha.
- Custom four-ABI Android AAR rebuilt from LibXray commit `75ccb623c807a1113a064278e3e544b0049c16a5`; installed SHA-256 `6a722b873f48f662a9b1a904d2553fd5bc07920f13375482ddb4552a0dc020c8`. Its 142 compiled modules and 415 notices were inventoried. JNI bridge, compiled pins and 16 KiB alignment verified.
- The first AAR validation correctly rejected four upstream-removed ping-location getters/setters. Nimbo has no callers. The revised gate accepts only that exact four-member removal set from the exact previous AAR hash; unknown baselines, partial sets, extra removals and active API losses still fail. The report explicitly records `existingApiPreserved=false` with the four upstream removals, rather than claiming complete public ABI identity.
- New upstream Darwin source, borrowed-descriptor ownership checks and opt-in sticky patch contexts verified. Real new-core sticky tests passed on the Windows host; the updated Darwin reconnect test compiled for macOS ARM64. It was not executed on macOS/iOS. The TUN stack rewrite requires phone acceptance for IPv4/IPv6, TCP/UDP, reconnect and throughput.
- Apple source/build locks are updated, but no new Apple XCFramework or IPA was built. No APK or desktop installer was built and no public beta assets were replaced. Existing iOS launch-recovery and Windows WFP fixes are unchanged.
- Original Git HEAD/branch/index are intentionally preserved; no commit, push, signing or publication performed.
