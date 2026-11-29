# Approved cloud branding implementation plan

**Goal:** Replace app and website branding with the approved September 23 cloud, preserving the original reference and unrelated work.

**Architecture:** One code-native SVG path supplies all platform templates. A full-bleed gradient SVG supplies the opaque raster master without the reference presentation tile. Existing Node/sharp packagers produce native assets; the site's existing HTML/PHP exporter and allowlisted ZIP packager produce the offline delivery.

**Tech Stack:** SVG, Node/sharp, Android vector resources, Apple asset catalogs, ICO/ICNS, existing site export tooling.

- [x] Snapshot all files in the generator output scope into `.codex-tmp/core-selection-branding/branding-20260923`, recording SHA-256 before mutation.
- [x] Copy the approved image byte-for-byte into `assets/branding/1.3.0-beta.1/approved-reference-2026-09-23.png`; define the refined cloud in `cloud.svg` and the same path in `cloud-template.svg`; generate an opaque full-bleed `app-icon-master.svg/png`.
- [x] Update Android adaptive raster scaling and branding revision; run `node scripts/generate-brand-master.cjs`, `node scripts/package-brand-root.cjs`, `node app/tools/generate-branding.cjs` sequentially.
- [x] Correct iOS symbol bounds and run `node iosApp/Tools/package-branding.cjs`; sync the source and root ICO to desktop and run its `apps/ui/scripts/package-branding.cjs`.
- [x] Replace website assets in `C:/Users/Danila/Documents/Nimbo-site/public/assets` at existing URLs and dimensions; preserve CSS and layout. Export using a database copy with `EXPORT_OUTPUT_DIR` and package using `tools/package-php-html.py`.
- [x] Run existing asset checks, check small glyphs and masks visually, validate archive paths/hashes/secret exclusions, record commands, changed paths and platform limitations. No app builds, launches, installs, deployment or core/settings/UI edits.
