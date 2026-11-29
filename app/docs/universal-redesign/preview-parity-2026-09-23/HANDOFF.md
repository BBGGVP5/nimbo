# Android universal-v2 — ready for unified compile

Status: implementation saved. **No Gradle run, APK installation, or native render performed.** This is a structural implementation handoff, not a claim of pixel parity or full runtime completion.

## What changed

- Native entry remains MainActivity → NimboMiniApp. Home is a centered, unboxed composition with the wordmark/version, circular theme/import actions, status/title, mandatory 118dp circle inside a 132dp outline, server divider, all subscriptions, independent expansion/info/ping/refresh actions, and connected-only live charts. Saved compact-button preferences no longer change the home composition.
- Settings is now a grouped navigation overview (Connection, Application, Profiles, Diagnostics) with standalone detail pages and Back. The former action grid and section tabs are no longer composed. All previous feature entry points remain available; app routing moved under Settings and Activity is the third bottom destination.
- Both appearance entry points render one implementation: system/light/dark/OLED, neutral/system/preset/custom colors, subscription branding, text scale, contrast, reduced motion, and launcher icon. Removed connection shape, decorative backgrounds, blur/transparency/corner geometry and alternative interface-style controls from those paths. Legacy persisted/synced layout choices cannot alter theme geometry.
- Bundled the user's nine approved static Golos Text/Manrope fonts, with OFL licenses. Typography uses Golos for body/controls and Manrope for headings/wordmark; monospace Signal labels are no longer the app typography. The fonts include Cyrillic.
- Provider info now has logo/identity, traffic/expiry/server/update facts, description only in info, and real provider links. Facts collapse to one column for narrow/large-font layouts and remain at most two columns on tablets.
- Shared settings rows, panel radii, actions, detail headers and dialogs now use the preview's neutral surfaces and density. Dialog title/close stays fixed above a scrolling body; import actions wrap and the editable configuration field can grow. Update popup is height-bounded/scrollable, update actions use the same button geometry, and sync labels no longer advertise removed glass/corner controls.

## Verification actually performed

- Inspected approved PNGs with view_image: android-preview, mobile-comparison, android-ping-320, ios-provider-info, desktop-settings; read app.js/style.css.
- Kotlin compiler PSI parser: **310 Kotlin files, zero syntax errors**. This checks Kotlin grammar only; it does not resolve APIs/types, compile Compose, generate resources or execute tests.
- Font resource references and explicit material icon imports checked; approved static font bytes copied directly, all nine include Cyrillic. Source checks are recorded separately.
- Native sidecar attempted API 33 Nebula_Post_Clean headlessly (read-only attempts plus one normal no-wipe cold boot). adb never became online; the final process exited without a surfaced guest error. API 30 Medium_Phone is unusable because its system-image directory is missing. No APK installed or app screenshots captured; no physical device touched. Logs/helper are in native-verification/.
- Workspace has no Git metadata. Starting copies of modified source files are under baseline/; changed-files.json records current paths and SHA-256 digests. Edits stayed within app/src and this handoff directory.

## Runtime limitations and coordinator checks

1. Run the unified Android/shared Gradle compile, resources and relevant unit/instrumented tests after all workers finish. This handoff cannot certify compile success.
2. Render MainActivity on an emulator at 320dp, 390–412dp and tablet width; repeat at system font scales 1.0, 1.5 and 2.0 in dark/light/OLED. Capture actual Android screenshots and compare the referenced PNGs, including spacing, typography, nav clearance and dialog/IME behavior. Native screenshots have not yet been produced.
3. Home: empty/imported profiles, long names, two subscriptions, expand each, info, ping, refresh, selection, and connected/disconnected/recovery states. Connected cloud/power transition and chart visibility require a real authorized VPN session; no simulated VPN/data added.
4. Traverse Settings → every group/detail, Back/system Back, app routing/search/rules, DNS/TLS, ping method/timeout/display, logs/notifications/statistics/firewall, backup restore, provider settings, language and launcher icon. Check scroll reachability and TalkBack labels/focus at large fonts. Some legacy implementation helpers remain in source but no style chooser is composed by the active appearance paths.
5. Verify real update discovery/download/error/pause/install and cross-device pairing/transfer/conflict flows using test infrastructure. This worker did not trigger those external operations. Material icons remain Android-native rather than a complete Lucide icon port; final glyph/spacing differences need native visual review.

## Changed source/resource inventory

- `app/src/main/java/com/danila/nimbo/ui/components/GlassHeader.kt` (modified)
- `app/src/main/java/com/danila/nimbo/ui/components/NebulaMorphicDialog.kt` (modified)
- `app/src/main/java/com/danila/nimbo/ui/components/NimboToolLayouts.kt` (modified)
- `app/src/main/java/com/danila/nimbo/ui/components/SettingsComponents.kt` (modified)
- `app/src/main/java/com/danila/nimbo/ui/components/UniversalPrimitives.kt` (modified)
- `app/src/main/java/com/danila/nimbo/ui/components/UpdateDialog.kt` (modified)
- `app/src/main/java/com/danila/nimbo/ui/screens/AppearanceSettingsScreen.kt` (modified)
- `app/src/main/java/com/danila/nimbo/ui/screens/AppProxySettingsScreen.kt` (modified)
- `app/src/main/java/com/danila/nimbo/ui/screens/CrossPlatformSyncScreen.kt` (modified)
- `app/src/main/java/com/danila/nimbo/ui/screens/LogsScreen.kt` (modified)
- `app/src/main/java/com/danila/nimbo/ui/screens/NetworkIntelligenceScreen.kt` (modified)
- `app/src/main/java/com/danila/nimbo/ui/screens/NimboMiniApp.kt` (modified)
- `app/src/main/java/com/danila/nimbo/ui/screens/SubscriptionDetailsDialog.kt` (modified)
- `app/src/main/java/com/danila/nimbo/ui/screens/UpdateScreen.kt` (modified)
- `app/src/main/java/com/danila/nimbo/ui/theme/Theme.kt` (modified)
- `app/src/main/java/com/danila/nimbo/ui/theme/Type.kt` (modified)
- `app/src/main/java/com/danila/nimbo/ui/theme/UniversalTheme.kt` (modified)
- `app/src/main/java/com/danila/nimbo/ui/screens/UniversalAppearanceContent.kt` (new)
- `app/src/main/res/font/golostext_bold.ttf` (new)
- `app/src/main/res/font/golostext_medium.ttf` (new)
- `app/src/main/res/font/golostext_normal.ttf` (new)
- `app/src/main/res/font/golostext_semibold.ttf` (new)
- `app/src/main/res/font/manrope_bold.ttf` (new)
- `app/src/main/res/font/manrope_extrabold.ttf` (new)
- `app/src/main/res/font/manrope_medium.ttf` (new)
- `app/src/main/res/font/manrope_normal.ttf` (new)
- `app/src/main/res/font/manrope_semibold.ttf` (new)
- `app/src/main/assets/font-licenses/golostext-OFL.txt` (new)
- `app/src/main/assets/font-licenses/manrope-OFL.txt` (new)

## Latest follow-up checkpoint

Parent gradle-retry.log finished with Android compileDebugKotlin successful and shared:desktopTest failed. After that finished run, the pending accessibility change was saved in UniversalPrimitives.kt and NimboMiniApp.kt: measure each heading word at current Android scaling, fit only the connection heading if a whole word exceeds the width, and keep the status bullet attached using nonbreaking spacing. System text scaling elsewhere is unchanged. Subscription info remains outside the expandable Surface with its own 48dp target. Source frozen again; parent must rerun Android compilation before APK visual verification.

Appearance presets now match the approved Neutral, Кобальт/Cobalt #7298EE, Лагуна/Lagoon #55B8B0, Терракота/Terracotta #C77E67. Custom color uses a single opaque HEX dialog rather than the legacy gradient picker. The original three compile errors were the private isLight extension references; they were changed to background.luminance().
