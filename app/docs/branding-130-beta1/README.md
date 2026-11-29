# Android branding1.3.0-beta.1 — completed handoff

## Result
VersionName1.3.0-beta.1/code18, unchanged package/minSDK/core. Existing UI design remains; no new navigation/layout. New default channel is beta only when no valid explicit channel exists on a prerelease build; saved stable and beta values remain authoritative. Stablebuild fallback remainsstable.

All Android app/system branding uses the supplied cloud: default launcher rasters resized from opaque master; adaptive foreground and themed glyph; Quick Settings tile; VPN/update notification small glyphs and notificationlarge master; static launcher shortcut; selectable legacyaliases and in-app iconpicker previews; generated constructor icons and context-free legacy CustomAppIconDrawable fallback. Existing legacy resource/component names are retained for upgrades, but old keyhole/badge art is no longer used. Colored icon choices remain, with the new silhouette; pearl uses a dark glyph for contrast. Subscription/provider logos and generic functional cloud symbols remain unrelated and untouched.

## Upgrade behavior
- Generated constructor cache refreshes once by brandingrevision while retaining saved colors/shape/style. Existing generated pinned shortcut is refreshed without requesting/creating one or changing selectedalias.
- Existing imported image and its saved shortcut are never replaced by migration. Missing/corrupt bitmap may regenerate from saved configuration; explicit imported bitmap content still takes priority.
- CustomAppIconDrawable retains remembered/file userbitmap; when unavailable in external launcher process, draws the newcloud instead of empty output.
- New customdefault background and first Nimbo preset are monochrome; explicit saved colors remain unchanged.

## Checks and limitations
- Full Android host suite443tests,0failures/errors/skips; shared focused ReleaseDefaults3tests,0failures/errors/skips.
- Command: `./gradlew.bat :app:testDebugUnitTest :app:compileDebugKotlin :app:compileDebugAndroidTestKotlin :app:compileReleaseKotlin :shared:desktopTest --tests '*ReleaseDefaultsTest' --console=plain` with AndroidStudioJBR.
- Firstgate2m38s; finalfrozenrecheck7s PASS. See gradle.log, gradle-final.log, test-summary.json.
- Newhostbranding7tests: cachepolicy/importpreservation, canonicalSVG/Kotlin/vectorpath identity, alladaptive/themedaliaswiring, PNGdimensions/alpha, manifest/shortcuts, palette/aliasidentity, noautomaticallyrequestedshortcuts. Updatedrelease-default suite4tests includes explicitstable preservation and stable->beta versionupgrade. Four newAndroidrenderinstrumenttests COMPILED ONLY.
- Node/sharp pixelQA5densitygroups PASS: opaque defaultPNG, alpha glyphcorners/solidcenter, adaptiveglyph maxradius27.84dp inside33dp/66dp circle on108dp canvas. See pixel-validation.json.
- Preview visually inspected: android-branding-preview.png columns masterraster/adaptive/themed/systemglyph. It is a packaging preview, not an Android device screenshot.
- No device/launcher instrumentation execution, therefore OEM masks/cache refresh behavior still needs physicaldevice check. Launcher cache refresh may require launcherreload after installing; no running APK was modified.
- Signed1.2.0 APKs checked against before-signed-apks.json, byte hashes unchanged. No release APK, signing, Gitcommit/push/publication, native/shared/iOS/desktop or masterasset edits by this worker.

## Exact changed paths
`changed-code-and-resources.json` contains172 exactrelativepaths+SHA256:170 app source/resource/buildpaths plus2packagingtools. `changed-source-paths.json` is the170subset. Most changes are densityPNG and compatibilityaliasXML replacements. No source deletions.

Nonresource source changes:
- app/build.gradle.kts
- app/src/main/AndroidManifest.xml
- app/src/main/java/com/danila/nimbo/model/UpdateInfo.kt
- app/src/main/java/com/danila/nimbo/ui/screens/AppIconSettingsScreen.kt
- app/src/main/java/com/danila/nimbo/utils/AppIconManager.kt
- app/src/main/java/com/danila/nimbo/utils/CustomAppIconDrawable.kt
- app/src/main/java/com/danila/nimbo/utils/CustomAppIconManager.kt
- app/src/main/java/com/danila/nimbo/utils/NimboBranding.kt (new)
- app/src/main/java/com/danila/nimbo/utils/PreferencesManager.kt
- app/src/test/java/com/danila/nimbo/network/StableReleaseDefaultsTest.kt
- app/src/test/java/com/danila/nimbo/utils/NimboBrandingTest.kt (new)
- app/src/androidTest/java/com/danila/nimbo/utils/NimboBrandingRenderTest.kt (new)
- app/tools/generate-branding.cjs (new)
- app/tools/verify-branding.cjs (new)

Android-only docs/evidence created under app/docs/branding-130-beta1: plan.md, README.md, before-source-hashes.json, before-signed-apks.json, changed-source-paths.json, changed-code-and-resources.json, test-summary.json, pixel-validation.json, android-branding-preview.png, gradle.log, gradle-final.log. These are not app runtime resources.

## Reproduction
Set NODE_PATH to installed node_modules containing sharp, then `node app/tools/generate-branding.cjs` and `node app/tools/verify-branding.cjs`. These read main-owned assets/branding/1.3.0-beta.1/app-icon-master.png, cloud.svg and cloud-template.svg; they never write thosemasters or signedAPKdirectories. Include main's rootbrandingassets in futureintegration: the hostcanonicalpathcheck also reads cloud.svg. No imagegeneration/Python imageediting used; only authorized platformresizing/packaging.

Source frozen, Gradle free; main notified. Rootcrossplatform plan remains main-owned.
