# Android UI consistency implementation plan

**Goal:** Apply the new device feedback: whole subscription card disclosure, provider description, aligned menus, real theme previews, compact consistent routing/apps/updates/terms/settings controls.

**Architecture:** Keep production state, preference persistence, legal text and update callbacks intact. Use native Compose theme tokens, 48dp touch targets, bounded content and shared surfaces; no alternate style selector or invented data. Parent owns common primitives/NimboMiniApp/appearance/terms. Workers own disjoint screens. Source freeze before final build.

**Tech Stack:** Kotlin, Android Jetpack Compose, existing PreferencesManager and UpdateManager, JUnit/Compose instrumentation compile.

- [x] Parent: baseline affected files; make NimboPanel optionally clickable, move accordion toggle to card non-action areas and preserve nested button event handling; remove disclosure footer; add provider description from model.
- [x] Parent: align every server overflow item with leading icon, consistent typography/48dp rows. Replace log retention button grid with compact current-value chooser.
- [x] Parent: theme picker visual cards for System/Light/Dark/OLED reflecting current accent, with real saved selection callbacks and responsive two-column layout.
- [x] Parent: restructure Terms display while preserving legal text and consent behavior; do not change policies.
- [x] Worker A: UpdateScreen.kt / update dialogs: compact unified cards, release info/download status/release notes and actions, preserving actual state callbacks, progress and failure handling.
- [x] Worker B: RoutingScreen.kt / AppProxySettingsScreen.kt: deliberate single grouped list, concise mode summaries, proper toolbar spacing and button hierarchy, preserve routing semantics and app selection.
- [x] Tests: card click toggles; info/ping/refresh/menu do not toggle; no footer; theme selection and icon actions maintain accessible targets. Compile instrumented tests only (emulator currently unavailable).
- [x] Verify `:app:testDebugUnitTest :shared:desktopTest :app:compileDebugAndroidTestKotlin :app:assembleDebug`, check fresh debug APK signature/DEX/checksums and deliver with limits.

## Result and limits
Final build succeeded. Android JVM 494 / shared desktop 110 tests pass; instrumented Compose tests compile but were not executed. Parent import fix after preliminary compile: RadioButton import. Update worker controller/callback comparison checks passed (29). APK debug signing verified, new DEX symbols found and removed disclosure footer absent. No network/core/consent-text changes.

UI behavior tests cover subscription-body tap, independent info/ping/refresh/menu actions, absent footer, and selecting theme preview cards. Source hashes unchanged during final build. Connected Pixel discovered; explicit install/visual-test question sent; no answer received and no installation/device interaction performed. Native visual QA remains pending, not claimed complete.
