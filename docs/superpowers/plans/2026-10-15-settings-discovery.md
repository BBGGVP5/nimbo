# Cross-platform settings discovery implementation plan

> **For agentic workers:** Execute the checklist inline in the existing checkout. The referenced superpowers execution skills are not installed; no delegated work is required.

**Goal:** Deliver the first independent slice of the approved roadmap: simple/advanced settings navigation and search on Android, iOS and desktop without modifying VPN configuration.

**Architecture:** Persist one presentation-only boolean per installation, defaulting to simple. Search includes advanced destinations without changing the mode. Existing destination screens and their settings remain intact; search navigation performs no connection, refresh or install operation.

**Tech Stack:** React/TypeScript, Android Compose, shared Compose Multiplatform/iOS NSUserDefaults.

## Scope and sequencing

This is not completion of the entire roadmap. Follow-up slices are (1) previewable support reports across platforms, building on existing mobile exports, (2) network-scoped verified auto-selection history and explanations. iOS currently uses an Xray leastPing balancer, unlike desktop/Android service-owned failover; changing it requires separate runtime design and device verification. The Windows startup crash remains unconfirmed without the affected machine's log.

## Task 1: Shared search policy

- [x] Add `shared/src/commonMain/kotlin/com/danila/nimbo/shared/ui/SettingsDiscovery.kt` and common tests. Matching uses whitespace-separated, case-insensitive tokens, treats whitespace-only input as empty, and includes hidden destinations only for a nonempty matching query:

```kotlin
fun matchesSettingsEntry(query: String, text: String, advancedOnly: Boolean, advanced: Boolean): Boolean {
    val tokens = query.trim().lowercase().split(Regex("\\s+")).filter(String::isNotEmpty)
    return if (tokens.isEmpty()) !advancedOnly || advanced else tokens.all { it in text.lowercase() }
}
```

- [x] Add the equivalent pure TypeScript policy and execute production-code tests with `node --test tests/settingsDiscovery.test.mjs` from `apps/ui`.

## Task 2: Real settings navigation

- [x] Desktop: update `apps/ui/src/pages/Settings.tsx`, add a labelled search and two accessible mode buttons. Persist only `nimbo.settings.advanced` in localStorage, tolerate unavailable storage. Search section names and explicit technical keywords; keep direct section links accessible. Style in `apps/ui/src/pages/settings-shell.css` using existing theme tokens, wrap at narrow widths.
- [x] Android: update the current `NimboSettingsScreen` in `app/src/main/java/com/danila/nimbo/ui/screens/NimboMiniApp.kt`, not the legacy SettingsScreen. Add `settingsAdvanced` to PreferencesManager. Build a typed destination list so search and normal navigation use the exact same callbacks. Core and DNS/transport are advanced destinations. Keep diagnostics accessible in simple mode.
- [x] iOS/shared: update `NimboSettingsScreen.kt` with the same navigation model. Add `settingsAdvanced=false` to NimboUiState in `NimboAppShell.kt`; persist/read it through the existing appearance whitelist in `IosComposeController.kt`. No VPN bridge action is emitted when searching or opening a local settings page.

## Task 3: Verify and preserve existing work

- [x] Add shared interaction coverage for hidden destinations, search reachability and mode changes emitting only the presentation key. Run `gradlew.bat :shared:desktopTest` with Android Studio JBR.
- [x] Extend the desktop browser harness to verify mode persistence, search across modes, empty results and narrow-width layout. Run `npm run build`, `npm run test:settings`.
- [x] Compile Android with `gradlew.bat :app:compileDebugKotlin`; if infrastructure prevents completion, retain the exact diagnostic and do not claim an APK build.
- [x] Review scoped diffs; mirror only changed files to the primary checkout after verifying unchanged baselines. Preserve the pre-existing modified vendored LICENSE and untracked artifacts. Do not publish or replace beta assets in this slice.


## Verification (2026-10-15)

- UI `npm run build`: passed (TypeScript and production Vite assets).
- Browser settings suite: 18 cases passed using installed Chromium headless shell 1223. Checks include persistence, search across modes, no extra native writes, 360/800/1100 widths, dark/light themes and three styles. Screenshots inspected at desktop and 360px widths.
- Node settings discovery and core selection: 19 tests passed.
- Android `:app:compileDebugKotlin`: passed with Android Studio JBR and explicit ANDROID_HOME. No APK or instrumented-device run claimed.
- Shared Compose full suite: 152/153 passed; `notificationFiltersClearConfirmationAndLongToastStayIndependent` fails with NoSuchElementException. Re-ran that exact test after temporarily restoring the three changed shared/test files from pre-edit backups: same failure on baseline. Restored new files in finally. No unrelated notification code was changed.
- Focused shared rerun: 8/8 passed, including settings mode/search actions, all existing settings subpage navigation, render smoke and release preview. iOS production Compose preview inspected; this is not an iPhone screenshot or an Xcode/IPA build.
- Mode keys are presentation only: desktop localStorage, Android SharedPreferences, iOS existing appearance bridge. Switching mode does not reset technical settings. This slice simplifies the destination list; it does not redesign all controls inside every detail page.
- Backup/evidence directory: `.codex-tmp/settings-discovery-20261015` in the primary project. Baseline hashes are checked before mirroring scoped files. Pre-existing vendored license changes/artifacts preserved. No remote push/release upload.
