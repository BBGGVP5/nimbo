# Beta 5 verification — 2026-09-05

- Android: `assembleDebug` successful; ARM64, ARMv7 and universal APKs under `app/build/outputs/apk/debug`, version 1.2.0-beta.5/build 16. These are debug-signed test builds, not release artifacts.
- Android unit tests: 323 passed.
- Shared desktop tests: 27 passed, including actual Compose renders of home/profiles/settings in four styles, plus narrow light-theme settings at 125% text scale.
- UI images: `shared/build/reports/ui-beta5`. These render the shared Compose implementation; they are not screenshots of native iOS UIKit/SwiftUI chrome or an Android device.
- Desktop: application and installer frontend production builds passed. `cargo test --locked -p nimbo-xray-config -p nimbo-subscription`: 95 tests passed.
- All seven desktop Cargo packages and both npm/Tauri apps report 1.2.0-beta.5.
- AmneziaWG module checksums, both ELF builds, six JNI exports, embedded module versions and packaged APK native hashes checked.
- Xray/NaiveProxy release audit and native hashes: `core-audit-2026-09-05.md`.

Not tested here: real-device AmneziaWG handshake/recovery, native iOS compilation/tunnel, Windows/Linux installer installation. No device was connected; Windows does not provide Xcode. IPA and full custom installers were not rebuilt or published.

Backup directory: `C:/Users/Danila/AndroidStudioProjects/Nimbo-backups/beta5-polish-20260905`.
