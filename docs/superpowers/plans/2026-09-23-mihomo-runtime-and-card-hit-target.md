# Mihomo Runtime and Profile Card Hit Target Implementation Plan

> **For agentic workers:** Execute the independent workstreams below in the existing task, preserving unrelated changes. The optional superpowers execution skills are not installed in this workspace.

**Goal:** Make the entire subscription tile expand/collapse, and replace placeholder Mihomo integration with verified, capability-scoped native runtime integration.

**Architecture:** Subscription cards own the toggle gesture; nested actions consume their gestures without double toggles. Mihomo retains full YAML and native group/provider semantics. Mobile bridges must share the existing LibXray Go runtime; unavailable TUN/kill-switch modes remain rejected before disconnecting a working tunnel.

**Tech Stack:** Kotlin/Compose, shared Compose, React/TypeScript, Rust/Tauri, Go 1.27.1, gomobile, Swift/C ABI.

---

## Task 1 — Whole card gesture ownership

Files: `app/src/main/java/com/danila/nimbo/ui/components/UniversalPrimitives.kt`, subscription call sites in `ui/NimboMiniApp.kt`, shared `NimboUniversalComponents.kt`, desktop subscription containers. Assigned to Huygens; no other UI edits in these files.

- [ ] Add coordinate-based interaction tests: tapping card blank area, description, quota and footer toggles once; enabled and disabled ping/refresh/info/menu do not toggle. Header remains keyboard accessible.
- [ ] Move click ownership to the actual card surface, not an outer modifier blocked by a nested Material Surface. Remove duplicate header ownership and standalone expand button.
- [ ] Compile Android instrumentation tests and run desktop interaction tests. Device instrumentation is not authorized; explicitly distinguish compilation from execution.

## Task 2 — Desktop supported Mihomo mode

Files in `C:/Users/Danila/Desktop/nimbo-app-main`: `apps/ui/src-tauri/src/mihomo_runtime.rs`, native connection admission, `CorePreferenceSetting.tsx`, full-profile/group views, `resources/mihomo`, existing tests. Assigned to Meitner.

- [ ] Cover native-binary availability and mode admission with tests: SystemProxy + verified binary is allowed, TUN/Both/kill switch are rejected before connection teardown.
- [ ] Bundle a hash-verified pinned v1.19.31 native executable, license and source manifest. Preserve full YAML import, groups and providers; do not convert YAML to a single Xray server.
- [ ] Make the picker reflect actual mode capability, leaving incompatible network modes unavailable with an explanation. Never silently change the user's connection mode or kill switch.
- [ ] Run native crate tests, `cargo check -p nimbo-ui --offline`, UI type check/build and focused interaction tests. No host proxy/VPN/firewall changes.

## Task 3 — Borrowed Android TUN descriptor

Files: `tools/native/mihomo-core` and its build script. Assigned to Erdos.

- [ ] Inspect pinned upstream TUN ownership, device framing and route side effects before implementing. Add tests for invalid FD, missing protection, cleanup, start failure and unsupported options.
- [ ] Implement trusted in-process Android start entry point with an owned duplicate FD, protected egress sockets, managed IPv4 TCP/UDP/DNS plan and no OS auto-routing. JSON/HTTP callers must not supply raw descriptors.
- [ ] Keep Darwin TUN explicitly unavailable until independently implemented and verified. Do not treat opening a port as TUN readiness.
- [ ] Run native host tests and Android cross-compilation. Record runtime/device gaps instead of marking mobile support complete.

## Task 4 — One mobile Go runtime and reproducible bridge

Files: `iosApp/GoBridge` and Apple build scripts (Leibniz); staged Android source/build script and wrapper under `tools/native/android-bridge` (parent).

- [ ] Resolve the merged module graph using exact LibXray v26.9.9 source and Mihomo v1.19.31, preserving AWG and diagnostics ABI. Apply dependency replacements at the root module, not only in a dependency.
- [ ] Add versioned Mihomo invoke/cancel/socket-protection exports alongside LibXray, never another independent Go shared library. Free C responses with the existing CGoFree contract.
- [ ] Build Android AAR in a staging directory before touching `app/libs/libxray.aar`; verify existing Java APIs and ABI contents. Abort promotion on graph/compiler/API incompatibility.
- [ ] Run combined host tests and source contract checks; Apple archive/IPA cannot be built on Windows and must not be reported as built.

## Task 5 — Integration evidence and deliverables

- [ ] Wait for source freeze from each worker, inspect diffs/baselines and re-run affected tests. Save logs and hashes under a new artifact folder.
- [ ] Build `:app:testDebugUnitTest :shared:desktopTest :app:compileDebugAndroidTestKotlin :app:assembleDebug --console=plain` with Android Studio JBR. Verify APK identity/signature/hash; do not install it on the connected phone.
- [ ] Report exactly which Mihomo modes/platforms work, which are compiled only, and which remain unavailable. Full mobile YAML storage, import/update/backup and foreground/background lifecycle must exist before claiming full mobile support.

## Safety and scope

No source control reset, publish, host network reconfiguration or phone installation. Existing icon/site/core-picker changes stay intact. No commits are possible in the source snapshots without Git metadata. A native bridge milestone alone is not full end-user Android/iOS Mihomo support.

## Execution checkpoint — 2026-09-24

- Whole-card production changes completed on Android/shared/Desktop; coordinate tests cover shared touch/mouse and the actual desktop browser component. Android instrumentation compiled, not run. 500 Android JVM and 113 shared JVM tests passed; signed APK is in `artifacts/mihomo-profile-tile-2026-09-23`.
- Windows x64 System Proxy integration, full-YAML/group/provider page, fail-closed admission and tests completed. A linked, embedded-UI portable debug ZIP was built and all 262 archive entries verified. Host proxy/VPN was not activated.
- Native Android borrowed-FD milestone completed and frozen, including session-owned IPv4 TCP/UDP and tunneled application DNS. Host suite repeated five times and ARM64 cross-compilation passed. Exact protocol/routing/DNS limitations are documented in `tools/native/mihomo-core/ANDROID-MILESTONE.md`; this does not enable Android application-level Mihomo.
- Apple single-runtime source bridge and merged module lock completed, portable tests passed. C ABI execution, Apple linking, Darwin TUN and IPA remain unverified/unimplemented as documented in `.codex-tmp/mihomo-ios-gobridge/REPORT.md`.
- Android gomobile wrapper, immutable-source staging builder and AAR ABI/API/core-pin verifier added. Early moving-source and offline-tool-metadata attempts were rejected and logged. The frozen four-ABI AAR subsequently built successfully; existing Java API, five bridge exports, pinned core metadata and 16-KiB ELF alignment passed verification. SHA-256: `79861ccc33e78255e5242460740337020609d4fbbe9fd1813e751dbe78839030`. No production AAR replacement or phone installation has occurred.
- Remaining end-user mobile work is real VpnService/PacketTunnel integration, complete profile persistence/import/update/backup, native group controls, stats/health/recovery, broader routing/protocol lifecycle coverage and platform validation. Do not represent the mobile bridge milestone as completed full support.
