# iOS settings parity — 2026-09-05

## Implemented in source

- Theme: system, light, dark, OLED. Composition-local colors also drive text, charts, controls and paper colors; UIKit navigation follows the same setting.
- Accent: nine presets, validated RGB hex entry and reset. Native navigation updates too.
- Android slider ranges: panel brightness 50–200%, glass transparency 0–100%, corners 25–200%, text 85–125%; individual resets.
- Interface styles: Glass, Material You, Dotted, Signal and Manga. Native navigation no longer treats every non-Manga style as glass.
- Independent 12 background palettes and 19 effect choices, now displayed as three-column previews. Background motion, icon motion, status particles and classic/compact connection controls remain wired.
- Haptics, ping at launch, ping after refresh, refresh at launch. Refresh is blocked while VPN is active/transitioning and manual attempts explain why.
- Settings included in backup; supported theme/accent/brightness/transparency/corners now exported/imported by synchronization instead of hard-coded defaults.
- Manga selected surfaces use opaque paper. Android icon animation is no longer cancelled when a tab loses selection.

## Subscription correction

Refresh and import now commit profiles without saving NetworkExtension preferences. `connect()` stages the latest saved server before tunnel start. Source recovery checks legacy embedded URLs; response metadata is saved only after successful parsing. Sync/backup fetch the URL instead of parsing URL text as a configuration. Errors are not swallowed in those paths.

Diagnostics: `IOS_SUBSCRIPTION_REFRESH_STARTED`, `IOS_SUBSCRIPTION_RESPONSE` (bytes/status only), `IOS_SUBSCRIPTION_PARSED`, `IOS_SUBSCRIPTION_REFRESHED` / `IOS_SUBSCRIPTION_REFRESH_FAILED`.

## Remaining work — do not claim full Android parity

- Alternate app-icon collection and native icon-selection flow.
- Multi-color accent/gradient editor and provider theme/logo handling.
- Full shared UI localization and language selection; most shared labels are still Russian.
- Bottom-navigation scroll auto-hide; device-tilt-driven glass lighting.
- Remaining connection/automation settings need platform-specific implementation and device testing; no dummy toggles were added for them.
- The Android blur-radius control has no equivalent wired in this implementation; the current native bar uses system materials. No inert blur slider is shown.
- Native utility sheets (QR, profile settings, diagnostics) still need the same appearance settings applied throughout.

## Verification and device acceptance

Shared tests cover theme selection, OLED black, valid/invalid hex, bounded/non-finite sliders, light-paper contrast and brightness isolation. Run:

```powershell
.\gradlew.bat :shared:desktopTest :app:compileDebugKotlin '-Pkotlin.compiler.execution.strategy=in-process' --console=plain
```

Native Swift/iOS cannot be compiled or run on this Windows host (no Swift/Xcode). No IPA was built or published in this task. A macOS build and device run remain necessary:

1. Import/refresh a subscription without granting VPN permission: servers and header metadata should appear; VPN permission errors must not become refresh errors.
2. Refresh a response with no supported servers: previous profile metadata/date must remain unchanged; a readable error must appear.
3. Update a subscription, then connect: extension must receive the new selected server configuration.
4. Refresh with connected VPN: no request, explanation shown. Rapid repeated taps: one request per root refresh operation.
5. Switch all styles and light/dark/OLED modes, inspect main/settings/server selection/native bar. Change accent, corners and text size; restart and verify persistence.
6. Export/import settings with numeric-only hex (e.g. 123456) and fractional brightness/corners; verify types and values survive.
7. Swipe/quickly change Android navigation tabs: outgoing animation must finish without snapping the gear or freezing a lifted icon.
