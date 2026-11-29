# Android Mihomo verification — 2026-09-27

## Implemented
- Core-aware ordinary Profiles screen: subscription chooser, group tabs, compact proxy cards, live/manual selection, latency measurements with cancellation.
- Removed the separate YAML dashboard navigation. File import remains in overflow.
- Native companion subscriptions are not duplicated in ordinary Profiles or Home. Companion objects remain in storage for core switching and the active connection target.
- Android runtime projection accepts the tested provider's generated settings without enabling host listeners or overriding VpnService route ownership.
- Physical-network DNS replaces the provider's `system` resolver in the runtime projection only. Original source is retained unchanged.
- Android flow ownership supplies package/UID for process routing; original TUN destination is preserved for fake-IP lookup.
- Selected groups and fake-IP allocation state are saved for reconnect.
- Explicit encrypted WebDAV profile upload/download in Sync settings, Android Keystore-protected credentials and conditional writes to prevent overwriting unknown remote changes.

## Verified locally
- Confidential provider source passes Android admission and native Mihomo parse with its proxy/rule graph retained; no credentials were committed as fixtures or printed in logs.
- Native Go test suite and fake-IP close/reopen regression pass.
- Android unit tests and Android instrumentation source compilation are run separately from native artifact verification.

## Still requires runtime verification
- No APK was installed, VPN started or network settings changed on the user's device.
- Device traffic, package routing, network DNS changes, automatic groups/failover and UI rendering have not been device-tested in this work.
- Cloud upload/download has transport/crypto unit coverage, not a real account integration test. This is explicit manual transfer, not background automatic synchronization.
- WebDAV UI/storage added here is Android-specific. iCloud and iOS/desktop cloud clients are not implemented by this change. iOS compilation/device checks are not claimed.
- The Android process bridge supplies package and UID, not arbitrary executable filesystem paths.

Artifact hashes and final build results are recorded separately on delivery.

## Final artifact
Android build: successful (assembleDebug, testDebugUnitTest, compileDebugAndroidTestKotlin). 549 unit tests, zero failures/errors. APK v2 signature verified; native library verified through AGP merge/strip packaging chain.
APK: artifacts/Nimbo-Mihomo-integrated-20260927-arm64.apk
APK SHA256: 625f2286009807081307ac1b654eb3a49de384cc5db4cba817cfc98e0fd1c333
AAR SHA256: 52a1336d47ad419484473abc3a6a6541b495191b19538572a9899f85a8ef0ae9
