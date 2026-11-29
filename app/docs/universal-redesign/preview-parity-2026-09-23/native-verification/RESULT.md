# Native APK verification — bounded attempt, 2026-09-23

## Concrete results

- Inspected the parent-supplied universal debug APK dated 20:12:02, 193,500,954 bytes.
- Package com.danila.nimbo, version 1.3.0-beta.1 (18), target SDK 37.
- SHA-256: 5b9303db232bf51e33dcd00c1159c2d5f3814efc0249e8fde43bb0c33df2f8b2.
- APK contains x86_64, x86, arm64-v8a and armeabi-v7a native libraries and all nine approved Golos Text/Manrope font files. Full inspection: apk-inspection.json.
- Started the existing Pixel_7 AVD on emulator-5580 with -no-window -read-only -no-snapshot, software rendering, Vulkan/file-backed quickboot disabled. No wipe.
- adb first reported offline; it never became usable, then the emulator exited with code 1. No APK was installed.
- Windows Application Error events during startup repeatedly report netsimd.exe crashing in ntdll.dll, exception 0xc0000005. The exact event is retained in netsimd-crash.txt. Emulator output ends after WHPX operational, without Android boot completion. This records the observed blocker, not a proven full causal diagnosis.
- Physical device appeared in adb inventory and was not accessed or installed to. All targeted commands used emulator-5580.
- No Android source changes or Gradle runs during this verification attempt.

## Not verified

No actual native Home/Settings/Appearance/Ping/dialog screenshots were obtained at either normal or 200% text, nor phone/tablet. The connected long heading and BS/provider info spacing therefore remain native-render verification gaps. Empty-account screens cannot prove those populated/connected states; no VPN connectivity or provider data was fabricated. Source layout and unit tests are not a substitute for these screenshots.

A working emulator/runtime is required before continuing actual capture with sidecar.py. Its expected-AVD guard must match the dedicated AVD selected for the next successful attempt (currently Nebula_Post_Clean in the helper; this bounded manual attempt used Pixel_7). Existing owner data must remain intact, and physical devices must remain excluded.
