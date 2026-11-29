# Native verification sidecar

Dedicated session: Nebula_Post_Clean, emulator-5580, API 33 x86_64.
Started headlessly, read-only, with no snapshot load/save. No wipe-data, pm clear, physical-device installation, or fake VPN state is used.

## APK checkpoint

Await an explicit parent-supplied debug APK from the integrated build. The 19:09 APKs were not installed: they predate the structural UI work.

From repository root:

```powershell
python app/docs/universal-redesign/preview-parity-2026-09-23/native-verification/sidecar.py status
python app/docs/universal-redesign/preview-parity-2026-09-23/native-verification/sidecar.py install 'ABSOLUTE_PARENT_SUPPLIED_APK_PATH'
python app/docs/universal-redesign/preview-parity-2026-09-23/native-verification/sidecar.py geometry phone
python app/docs/universal-redesign/preview-parity-2026-09-23/native-verification/sidecar.py launch home
python app/docs/universal-redesign/preview-parity-2026-09-23/native-verification/sidecar.py capture phone-empty-home
```

The install helper verifies the emulator identity and boot completion, then creates a separate Android test user inside the read-only AVD session before installation. It records APK SHA-256 and original display/user settings. Existing owner app data is never cleared. If guest/user creation or x86_64 installation is unsupported, capture the exact error rather than wiping or switching to a physical device.

## Capture sequence after installation

- Home, disconnected and empty. Inspect the PNG with view_image; do not treat an accessibility dump as rendering evidence.
- Import (+ button, observed text/content-desc) → screenshot → close → compare Home state.
- Settings → screenshot top and scrolled groups. Tap Appearance by observed XML bounds → screenshot. Toggle light/dark, select each approved accent and confirm visual/radio state. Custom color: invalid hex disabled, valid hex applies, Cancel/Back leaves the prior color.
- Back to Settings (UI Back and Android Back separately) → Ping → method list and timeout → screenshot → change selection without running a network test → back and reopen to confirm selection survives.
- Repeat at narrow 320dp, normal 390dp, tablet 800dp, and 2.0 system font scale; include large-font import and custom-color dialogs and IME. No screenshots are generated or edited; adb captures actual frames.
- Mouse hover is secondary on Android: inspect pointer/hover on an emulator only if supported, and keep the same selected state as touch. Do not use desktop/native Windows UI.
- Provider info and real connected charts cannot be verified from an empty account without real authorized subscription/VPN data. Do not fabricate them.

`tap` only acts on a unique observed node in a fresh XML dump. `capture` writes a PNG plus XML. Commands always use `-s emulator-5580` and refuse a non-emulator or wrong AVD. `geometry` uses temporary display overrides in the disposable session: phone 780×1688 at 320dpi, narrow 640×1440 at 320dpi, tablet 800×1280 at 160dpi.

## Compile follow-up

Parent's first integrated compile reported three errors, all the private/unresolved NebulaColors.isLight extension in newly extracted files. Fixed using public background.luminance(). Approved Neutral/Cobalt/Lagoon/Terracotta names and exact colors are now set; custom appearance no longer calls the legacy gradient picker. Kotlin PSI syntax checks pass (310 files); this is not a successful Gradle build. Parent will rerun Gradle; this worker does not run it.
