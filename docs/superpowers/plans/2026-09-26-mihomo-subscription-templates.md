# Mihomo subscription templates implementation plan

> Inline execution in the current task. Build an APK; do not install on a device.

**Goal:** Existing subscription links supply their server-rendered Mihomo profiles and groups without requiring the user to find and import YAML manually.

**Architecture:** Keep the canonical Nimbo/HWID identity when requesting the public Mihomo format endpoint. Preserve the normal subscription alongside a separate native YAML profile, using the actual YAML endpoint as its refresh source. Reuse the same fetch/projection path for manual refresh, background refresh and discovery when opening Mihomo profiles.

**Tech Stack:** Kotlin, OkHttp, Compose, existing native Mihomo inspector, JVM regression tests, Gradle.

### Tasks

- [x] Add `MihomoSubscriptionFetcher.discover(sourceUrl, includeOriginal)` returning the exact endpoint plus inspected native documents. Normalize only known public format suffixes, keep query credentials and never duplicate `/mihomo`.
- [x] Send canonical Nimbo version, HWID, OS and device headers on YAML requests and same-origin redirects. Retain bounded UTF-8 reads and safe diagnostic codes.
- [x] Add a pure companion-profile projection which preserves the normal subscription, raw YAML, stable identities, custom names and unrelated profiles. Add regression tests for refresh, multiple named templates and failures retaining the last good source.
- [x] Attach discovered templates to `SubscriptionInfo`; reconcile them in foreground and background persistence. Do not replace a selected or active native document during discovery.
- [x] Discover missing templates from saved subscriptions on opening the Mihomo screen; provide a retry action and a useful error when the service returns no Mihomo configuration. Replace stale limited-runtime copy.
- [x] Run focused JVM tests, Android unit suite and `:app:assembleDebug`; verify the APK output. Leave real-provider and device checks explicitly unverified without their inputs.

### Regression cases

```kotlin
// https://sub.example/token/json?key=a%2Bb -> /token/mihomo?key=a%2Bb
// ordinary response -> server-rendered YAML with native groups
// imported YAML already at /mihomo -> exactly one request
// two named templates -> stable distinct profile IDs across updates
// existing normal profile + refreshed native companion -> both retained
// denied/invalid template response -> last valid native profile retained
```

Verification: `./gradlew.bat :app:testDebugUnitTest :app:assembleDebug --no-daemon`.

Protocol reference: Remnawave `REQUEST_TEMPLATE_TYPE.MIHOMO = 'mihomo'` in the official backend contract.

## Verification result — 2026-09-26

- `:app:testDebugUnitTest :app:assembleDebug --no-daemon`: BUILD SUCCESSFUL after the final source changes.
- 98 test suites, 538 tests, 0 failures/errors/skips; 12 new template-discovery/projection tests.
- ARM64 APK v2 signature verified with Android SDK apksigner.
- APK: `app/build/outputs/apk/debug/Nimbo_v1.3.0-beta.1_arm64_v8a_debug.apk`
- SHA256: `EFEB9DEA214375EE48FEF9891D7E4E12149823015690434DF8B09EBC94DCB4CD`
- Inspected packaged DEX: includes the new parent association and template diagnostics.
- Existing native AAR is unchanged: `8439ADC0AACF96FEDF5D499577CDFBC668210B3B193E1AC9F6937BD70173BA0D`.
- Nothing installed on a device. No live BBGGVP5 subscription URL was provided; provider-specific delivery and device UI/network behavior remain unverified.
- Discovery uses the public Mihomo format route. It imports the configuration/documents the service actually exposes; it cannot enumerate private panel templates absent from that response.
- Last-good YAML survives optional fetch/parse/access errors; an 8-second request budget includes redirects. Source mirrors update existing companion profiles rather than duplicating them.