# Background UI polish — verification

## Android changes

- `BackgroundHealthPanel.kt`: settings-style battery icon and bold header, expand chevron with accessibility state, separate icon/status rows, compact run history, styled full-width actions with 48 dp minimum height. Manga and Dotted receive their own control geometry. Raw Android standby bucket text removed from this user-facing panel; diagnostic reporting remains unchanged.
- `NimboMiniApp.kt`, `WindowsProfilesList`: server lazy-item backing uses theme `panelFill`, not opaque `surface`. Preserves theme transparency and reduced-transparency preference. Lazy composition, selection overlay, keys and callbacks are unchanged. Popup menu opacity is unchanged.
- No changes to VPN, worker scheduling, permissions, subscription refresh or reconnect behavior.
- Pre-edit backup: `artifacts/background-ui-before-20260906.zip`.

## Verification

- `:app:compileDebugKotlin :app:testDebugUnitTest :shared:desktopTest` — successful; XML results total 350 tests, 0 failures/errors/skips.
- `:app:assembleDebug :app:testDebugUnitTest` after final text edit — successful.
- UI/device verification unavailable: no ADB devices; existing AVDs refer to absent SDK system images. No screenshot or on-device validation is claimed.
- ARM64 and universal debug APKs: `artifacts/android/background-ui-20260906/`.

## iOS rebuild

- Shared iOS `ProfileServerCard` already uses `nimboControlSurface` (and separate Manga paper), so the Android-specific opaque list backing is not present there. No unrelated shared or iOS source edits were made.
- Rebuild requested by user: https://github.com/BBGGVP5/nimbo/actions/runs/33990068271
- Source commit remains `29367719e8fc7fc0faee9f2317867a49fcdc5301`; workflow dispatched on `codex/ios-unsigned-build`, version `1.2.0-beta.5`, Packet Tunnel and Control Widget enabled.
- iOS bundle contract validation passed. No release/tag publication requested or performed.
- IPA build succeeded: build 159. Downloaded to `artifacts/ios/run-33990068271/Nimbo_v1.2.0-beta.5_ios_resignable.ipa` (34,180,374 bytes).
- SHA256 matched runner manifest: `6a6f64339b36b0bf832ce54528b64ad13eb957f2d6578b8968e409a443663ba9`. Verified ZIP integrity, main app / Packet Tunnel / Control Widget executable and version metadata, geoip/geosite, packet-tunnel entitlements, absence of embedded provisioning profile.
- Temporary remote artifact `9976519091` deleted after local verification. Local IPA retained. Re-signing with suitable entitlements is required; no physical iPhone VPN test was performed.
