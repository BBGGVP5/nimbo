# Android device feedback follow-up

User screenshots exposed issues in the native Android implementation, not the shared desktop-rendered Compose screenshots. This follow-up targets Android. It does not assert desktop/iOS parity or device runtime verification.

## Changes

- Fixed actual accent resolution: the legacy Signal style no longer forces orange; custom color uses customAccentColor rather than a legacy gradient seed. Material and app controls share the resolved accent. Explicit provider color is a reversible overlay; choosing a personal color disables that overlay without overwriting personal preferences. Both Activities receive reactive provider values.
- Replaced direction-dependent full-page/subscription/settings-detail motion with a consistent short fade and no interpolated page height. Disabled motion remains immediate.
- Removed duplicate branding from detail headers; kept a bounded Back button. Activity is a root destination without a Back button. App routing no longer doubles horizontal header padding. Screens without the floating bar do not reserve its height.
- Increased connection button from 118 to 156 dp (ring 132 to 172). Cloud still means connected, not connecting.
- Compact server rows place latency and independent actions alongside the name/protocol instead of a second large ping block. Latency text is larger; a successful high latency no longer uses the unavailable gray. Measurements/estimation algorithm are unchanged by this UI adjustment.
- Speed plot 96 to 56 dp, memory plot 96 to 40 dp; values/units inline, less redundant labeling, real sample/timing data retained. Disconnected widgets remain hidden.
- Notification banners have safe insets, bounded width, compact content, accessible close, one accessibility-aware lifetime owner. History is reactive with grouped settings and filters.

## Explicit Auto mode

- Auto is a selectable radio row in the primary Profiles accordion, a profile's server screen, and the expanded home subscription.
- Selecting Auto while disconnected saves the profile and does not connect. The normal connection button honors it. A concrete server tap clears Auto. Disconnect stops work but retains the selected mode for next connection.
- On an active tunnel, applying a newly selected mode follows the existing allow-switch-while-connected preference.
- Profile identity is persisted separately from the last connected node. UI shows the actual connected server and opens the correct selected profile. Empty/deleted Auto profiles do not silently fall back to a manual server.
- The VPN service owns health/recovery while the Activity is closed. A shared generation guard invalidates queued work and stale permission responses after manual selection/disconnect. Healthy sessions do not chase small latency changes; failover retains three failed checks and a 90-second minimum dwell.
- Auto recovery is enabled by choosing Auto even if the separate manual auto-reconnect option is off. AWG health remains limited to engine/handshake evidence. No geographical proximity guarantee or live LTE success claim.

## Validation

- 478 Android unit tests passed (including accent resolution, notification timeout, mode policy and operation cancellation).
- 110 shared tests passed in the integration run.
- Android instrumented UI tests compile, including passive Auto selection and the updated control/chart dimensions. They were not executed; the emulator remains unavailable.
- Debug APK assembly passed. Final frozen-source command/log: `device-feedback-delivery.log` in this directory.
- No private subscription requests, TLS weakening, release signing, publishing, device installation or emulator configuration changes.

Theme-worker baseline/diff: `C:/Users/Danila/AndroidStudioProjects/Nimbo/.codex-tmp/theme-device-feedback/changes.diff`.
Build output: `C:/Users/Danila/AndroidStudioProjects/Nimbo/app/build/outputs/apk/debug/Nimbo_v1.3.0-beta.1_universal_debug.apk`.
