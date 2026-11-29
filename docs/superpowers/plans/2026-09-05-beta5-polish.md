# Nimbo 1.2.0 Beta 5 — version, materials, core audit

Implementation stays in this task; no publication or automatic device installation.

- [x] Back up mobile sources and desktop manifests outside the projects.
- [x] Align Android `app/build.gradle.kts`, iOS `iosApp/project.yml`, unsigned build script/workflow, desktop Cargo/npm/Tauri manifests and locks to 1.2.0-beta.5; mobile build 16.
- [x] Audit official XTLS/libXray, XTLS/Xray-core, klzgrad/naiveproxy and the bundled WireGuard runtime. Do not downgrade to GitHub's older latest alias. Only replace verified binaries when a newer compatible release exists.
- [x] Refine shared `NimboGlass.kt` depth hierarchy: quiet controls and panels, restrained floating chrome, no rainbow rim on every nested card. Keep opacity preferences and readable overlays.
- [x] Align Android cards and shared iOS typography/material surfaces: neutral secondary surfaces, clear selection, preserve Manga ink and Dotted geometry.
- [x] Add regression tests for material hierarchy and release notes; document actual core versions and any unresolved runtime updates.
- [x] Run shared desktop tests, Android compilation/tests, desktop frontend builds and manifest consistency checks. Native iOS validation requires macOS/Xcode and remains explicitly unverified locally.

Design direction: keep Nimbo identity and user palettes. Prioritize content over container chrome; do not replace styles or introduce a new theme. UI changes affect rendering, not connection/subscription behavior. The Android core update is isolated in the version-pinned JNI bridge.
