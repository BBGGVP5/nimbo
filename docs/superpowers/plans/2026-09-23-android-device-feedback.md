# Android device feedback implementation plan

**Goal:** Correct the installed Android UI shown in the user's screenshots and make Auto a clear persistent connection mode, not a one-shot diagnostic.

**Architecture:** Keep production Compose and VPN service ownership. Unify navigation transitions and accent resolution at their existing boundaries. Reuse the service's route-health monitoring rather than inventing geographic or successful-probe data. Manual server selection remains explicit and stops Auto; disconnection must cancel pending selection.

**Tech Stack:** Kotlin/Compose, Android foreground VPN service, Gradle/JUnit.

## Work slices

- [ ] Parent: `ui/screens/NimboMiniApp.kt`, `ui/components/UniversalPrimitives.kt`: replace directional page motion with one short fade (respect disabled animations), compact rows/telemetry and larger connection control. Put Auto alongside server choices in expanded profile cards and home connection mode, preserving existing callbacks. Remove misleading one-off verification copy.
- [ ] Theme worker: `ui/theme/*`, `ui/screens/UniversalAppearanceContent.kt`, notification components/screen: trace saved palette through actual theme consumption; apply all chosen accents consistently, neutral foreground contrast, compact bounded notifications and grouped controls. Add regression tests. Do not edit parent UI file.
- [ ] Service worker: `vpn/*`, `MainViewModel.kt`, preferences if required: audit persistent Auto, cancellation, healthy-route stability and confirmed failover. Add regression tests; no direct-network success fallback, TLS relaxation, private subscription requests or invented ping. Expose exact API for parent UI wiring.
- [ ] Parent integration: review independent changes, run `:app:testDebugUnitTest :shared:desktopTest :app:assembleDebug` with Android Studio JBR. Inspect source/production component evidence; do not repeat the broken emulator retries or claim native screenshot validation.

## Acceptance cases

- Selecting any preset changes visible primary controls immediately and persists; restoring old gradient/palette options cannot override it unexpectedly.
- Settings forward/back and bottom-tab changes share a predictable fade; no vertical/horizontal switching or animated height jumps.
- Server rows keep title/protocol together and place latency/actions compactly without pushing each row to two large cards. Controls stay accessible at large text.
- Auto is visible in profiles, remains selected on reconnect, and only fails over after confirmed protected-route failure. Manual selection/disconnect cancels old work. A healthy route does not chase tiny ping changes.
- Tests and build failures are reported honestly; debug artifacts are not a release or evidence of working LTE on the user's network.
