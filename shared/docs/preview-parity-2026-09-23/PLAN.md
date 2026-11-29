# iOS/shared universal-v2 parity implementation plan

**Goal:** Make production shared/iOS routes use the approved universal composition with real data and actions.
**Architecture:** Compose owns the common pages; SwiftUI owns floating native navigation and platform sheets. Legacy appearance keys remain wire-compatible only and cannot select another layout.
**Tech stack:** Kotlin Compose Multiplatform, SwiftUI, existing desktop render/interaction tests and Swift grammar parser.

- [x] Lock shared rendering to universal surfaces and round connection action; remove old appearance controls and iOS persistence/import restoration.
- [x] Match the home header, connection hierarchy, subscription accordion and responsive information facts to the inspected four PNGs and preview app.js/style.css.
- [x] Align native navigation, profile details, update/sync/dialog presentation and reachable nested pages; preserve operational callbacks.
- [x] Add production render/interaction regressions for legacy persisted input and phone/tablet/large text.
- [x] Run available Swift/source checks only. Hand off Gradle rendering/tests to the coordinating worker. Record actual compile/render limitations and changed paths.

No Gradle, no remote uploads, and no writes outside shared/src, iosApp/Nimbo and the two permitted documentation directories. The workspace has no .git; the baseline hashes and copies here preserve the starting files for review.
