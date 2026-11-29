# Mihomo Android upstream-runtime implementation plan

> Inline execution requested. No commits and no device installation.

**Goal:** Make Android run the pinned upstream Mihomo TUN/runtime for the original profile instead of the custom limited packet dispatcher, while keeping Android-owned routes, DNS, per-app policy, protected egress and lifecycle explicit.

**Architecture:** Android VpnService remains the sole owner of the original TUN descriptor and Android route/app policy. The Go adapter duplicates the descriptor, validates it, feeds a host-owned projection of the parsed Mihomo config to the pinned native TUN listener and uses upstream Mihomo dispatch for protocols, DNS, rules, groups and providers. Never silently discard a host-level option; either map it to Android/native policy or reject it with a field-specific message.

**Tech Stack:** Kotlin/VpnService, Go 1.27.1, pinned Mihomo v1.19.31 + patched lifecycle sources, sing-tun/gVisor, Gradle APK build.

---

### Task 1: Replace custom mobile packet router with upstream Mihomo TUN

**Files:** `tools/native/mihomo-core/runtime.go`, new Android owner file, `tools/native/mihomo-core/runtime_test.go`, `tools/native/mihomo-core/mobile_test.go`.

- [ ] Test the projected TUN config: original source hash is unchanged, Android owns FileDescriptor/routes/addresses/MTU, all proxy/rule/provider/DNS/group objects remain native, unsafe host listeners/route mutation fail closed.
- [ ] Start the pinned `listener/sing_tun` with the owned duplicate and gVisor stack; call native Mihomo proxy/rule/resolver initialization, not `mobileSession` traffic routing.
- [ ] Join the native listener, providers, outbound groups and TUN reader before closing the duplicate; restore adapter-owned globals on stop/failure.
- [ ] Run host and `with_gvisor` Go suites; cross-compile Android arm64.

### Task 2: Map Android VPN settings to native/OS policy

**Files:** `app/src/main/java/com/danila/nimbo/vpn/MihomoManager.kt`, `VpnInterfaceBuilder.kt`, focused unit tests, `tools/native/mihomo-core/AndroidTunPlan` and API docs.

- [ ] Map IPv4/dual-stack, DNS mode, per-app allow/bypass, LAN policy, UDP policy and selected routing mode where the platform/API provides exact semantics.
- [ ] Keep unsupported Xray-only modules, kill-switch and hotspot options explicit unless a tested Mihomo mapping exists; do not silently erase preferences.
- [ ] Exercise each preference compatibility and generated VpnService.Builder plan with JVM tests.

### Task 3: Preserve native groups/providers and automatic-choice behavior

**Files:** Mihomo bridge API, Android manager/profile UI and Go tests as needed.

- [ ] Verify upstream `select`, `url-test`, `fallback`, `load-balance`, dynamic proxy providers and provider refresh schedules from the original YAML.
- [ ] Keep user-triggered “Авто” a single explicit selection and distinguish it from configured native automatic groups; never add a polling/reselection loop.
- [ ] Keep snapshots and UI actions live against provider membership and read back successful selections.

### Task 4: Build and final verification

- [ ] Run Go host + gVisor tests and all Android JVM/instrumentation-compilation tests.
- [ ] Rebuild merged AAR and debug APK for existing supported ABIs, verify hashes/signatures and package contents.
- [ ] Do not install on the Pixel. Record unsupported platform/device verification separately; do not claim network-leak or remote-server validation from compilation.
