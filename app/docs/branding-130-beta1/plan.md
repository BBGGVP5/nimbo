# Android1.3.0-beta.1 branding plan

**Goal:** Supplied monochrome cloud replaces Android branding without UI redesign or changing signed1.2.0 artifacts.
**Architecture:** Reproducible Node/sharp packaging from main-owned master/SVG. Shared cloudpath in generated VectorDrawables and a small Kotlin branding helper; adaptive layer centrally fitted inside66dp safezone on108dp canvas. Existing aliases/choices remain, generated constructorcache migrates once while imported images survive.
**Tech stack:** Android resources, Kotlin, Node/sharp (packaging only), JUnit and compiled instrumentation.

- [x] Snapshot app source/build hashes and signed1.2.0 APK hashes to identify exact owned diff and prove old APKs untouched.
- [x] Add app/tools/generate-branding.cjs reading assets/branding/1.3.0-beta.1 without editing masters. Resize default opaque launcher raster per density, transparent foreground/monochrome raster, vector glyphs for systemsmall/QStile, all legacyalias foregrounds, notificationlarge master. Remove oldbadge from active branding wiring, retain aliases/palette/customimages.
- [x] Update manifest/staticshortcut/defaultpicker to ic_launcher; existing normal/themed/adaptive and legacyresource IDs resolve newart. Replace oldpicker fallback withnewglyph.
- [x] Add NimboBranding helper and fallback drawing for CustomAppIconDrawable when privatebitmap unavailable. Add pure generatedcache revision policy; refresh oldgeneratedcache/pinnedshortcut onupgrade only; never reset importedimages/preferences or requestnewshortcut automatically.
- [x] Bump app/build.gradle.kts version1.3.0-beta.1/code18. Update Android channel fallback to beta for unset preference on prerelease builds; preserve explicit stable/beta. No historical release notes rewrite.
- [x] Add targeted unitresource/metadata/cache-policy/channel tests and Android rendering checks for vector alpha/glyph/customfallback. Add Node pixelvalidation (dimensions/opaque master/alpha/safezone) plus previewcontactsheet under app/docs.
- [x] Coordinate Gradle withmain, run complete Android unit tests and debug/release/instrumentation Kotlin compilation only. No APK/signing/publication/commit. List exact changedpaths and limitation: device/launcher rendering instrumenttests compiled unless deviceavailable.

