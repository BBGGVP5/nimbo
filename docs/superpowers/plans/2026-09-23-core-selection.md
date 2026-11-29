# Cross-platform core selection implementation plan

**Goal:** Expose a persistent, runtime-enforced core preference on Android/iOS/desktop without claiming unavailable Mihomo TUN execution.

**Architecture:** Wire IDs auto/xray/awg/mihomo shared by platform contracts. Auto preserves prior protocol dispatch. Explicit incompatible or unavailable choice fails before tunnel mutation; it never silently falls back. Keep full Xray/Mihomo documents distinct, no lossy conversion. Changing preference applies at next connect, not by silently disrupting an active tunnel.

**Discovery:** tools/native/mihomo-core has real managed loopback runtime, but StartIOS is PLATFORM_UNAVAILABLE and Android packaging/TUN protection are absent. Full mobile Mihomo remains a separate incomplete integration, not a reason to fake a ready picker. Existing source gates retained.

- [x] Parent Android: add pure core policy + regression tests, persistent reactive preference, settings picker with availability labels, central connection admission/Auto candidate filtering before startup plus deep service guard. First pass: 500 Android JVM tests and shared desktop tests pass; final integrated build remains.
- [x] iOS worker: persistent preference + SwiftUI settings + connection/extension compatibility admission; explicit unsupported Mihomo. Preserve tunnel/NE settings behavior; report unbuilt Apple scope.
- [x] Desktop worker: persisted choice + visible settings + backend authoritative admission, inspect existing engines, no fake Mihomo runtime; test types/build if toolchain available.
- [x] Parent: inspect integrations and ensure no default or hidden runtime changes, verify tests and compile Android APK. No installation to USB phone (user refused).
- [x] Document exact location per platform, verified build artifacts and limitations. Do not report full Mihomo or iOS binary done.

## Added user requests during implementation

- [x] Generate a similar refined cloud proposal separately; user explicitly approved replacement.
- [x] Icon screen worker: fixed safe-area header, adaptive preset grid and separate constructor tab; parent compilation pending.
- [x] Branding worker: propagate approved cloud into canonical app/monochrome assets on Android/iOS/desktop and website (website explicitly requested afterward). Keep original proposal.
- [x] Package ready-to-upload site files as ZIP, preserving hosting requirements; do not deploy.
- [x] Build final Android APK after all Android sources/assets are frozen. Still no USB install or launch.

