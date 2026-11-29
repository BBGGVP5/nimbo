# Mihomo subscription presentation and protocol delay plan

**Goal:** Show the actual subscription description, improve the subscription chooser and information UI, and make the ping/latency action work without connecting VPN.

**Architecture:** Use the existing Mihomo URLTest path for live sessions. Add a serialized one-shot native outbound URLTest for a declared server when disconnected; it constructs no TUN, listeners or provider tickers, and binds outbound sockets to Android's physical Network. Groups/provider-only/chained members stay live-session-only rather than being misrepresented as tested. Read metadata from the parent subscription, never from a stale native companion alone.

**Files:** `tools/native/mihomo-core/runtime.go`, `standalone_probe.go`, `platform.go`, native tests, `app/src/main/java/com/danila/nimbo/mihomo/MihomoStandaloneProbe.kt`, `MihomoBridge.kt`, `ui/screens/MihomoProfilesScreen.kt`, `MihomoProxiesScreen.kt`.

- [x] Add native one-shot protocol URLTest with source admission, bounded timeout, cancellation, physical DNS, no VPN state mutation and unit tests.
- [x] Add Android physical-network binding and cancellable bridge; keep live-session path distinct.
- [x] Show current parent announcement and metadata in card and theme-aware subscription sheets.
- [x] Put a ping action on the subscription card and near the group list; show progress, no-response and live-session-only states.
- [x] Compile Android Kotlin and instrumentation sources; run Android and native tests.
- [x] Rebuild/verify four-ABI native AAR and signed ARM64 debug APK; do not install on the device.

Verification: pinned Go native tests passed; 549 Android unit tests passed; instrumentation Kotlin compiled; APK v2 signature valid; packaged arm64 JNI equals final AAR after AGP strip. No device runtime/UI screenshot test.
APK: artifacts/Nimbo-Mihomo-profiles-ping-20260927-arm64.apk
SHA256: 4bd079823877e75259bb0f0b85e22a136811bac5eb87d24efb2677a816cca06c
