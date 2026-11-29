# Publish stable Nimbo and rebuild NebulaGram

**Goal:** Deliver Nimbo1.2.0 stable with new user-built Android APKs and newly rebuilt iOS/desktop; deliver NebulaGram Android/iOS including native per-server Nimbo Ping; repair responsive new-design preview separately.

**Scope:** User explicitly requests publication now. Keep old Nimbo1.2.0 design. Do not claim physical LTE ping cause fixed. Do not publish unrelated dirty NebulaGram edits or private subscription data.

## Parallel ownership
- Main: Nimbo build dispatch, artifact download and full14-file integrity gate, stable GitHub release and delivery.
- Ramanujan: validate/stage exact user APKs20:04, preserve old baseline reports.
- Jason: selective NebulaGram ping source integration, rebuilt native bindings and Android pipeline; coordinates exactSHA with iOS worker.
- Descartes: NebulaGram iOS native/framework/IPA build and verification at coordinatedSHA.
- Bacon: adaptive preview HTML/CSS/JS only, multi-resolution/zoom-equivalent tests and new screenshots.

## Execution
- [x] Check repository statuses and final inputSHA; dispatch Nimbo iOS and desktop with publish=false.
- [x] Verify3 new signed APKs (same certificate,1.2.0/code17,LibXray26.9.9,AWG,Deadline/Diagnostics markers).
- [x] Confirm NebulaGram existing build/signing approach and branch, integrate only reviewed ping paths; rebuild core binaries, not just overlays.
- [x] Download new Nimbo IPA/10desktop packages; validate versions/architectures/checksums and native provenance; keep final reports separate from old baselines.
- [x] Verify release notes and14asset links, create draft at reviewed sourceSHA, upload14files+14individualsha256, audit then publish stable/latest. Never use old assets as if they were rebuilt.
- [ ] Deliver NebulaGram APK/IPA with accurate signing/testing limitations; no unsigned artifact called signed.
- [x] Reproduce screenshot layout issues at narrow window/zoom, fix chart/title/meta flex sizing, test320..1920 widths and short heights; show corrected preview.

Build failures must be investigated before retrying; no CI watch automations, no publication before integrity checks pass.

Nimbo published andverified: published-release.json. NebulaGram binaries stillpending fullappCI; native rebuilds passed.
