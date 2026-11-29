# Scanner ownership and native-sheet follow-up

**Goal:** remove the concrete capture/MainActor boundary risk without changing QR payloads, shared Compose, VPN, signing or deployment.

**Architecture:** a non-UI serial-queue capture owner configures/starts/stops the session and receives metadata; MainActor owns the preview/controller and UI callbacks. A lock-protected cancellation request and portable lifecycle policy reject permission results and queued events after suspension, replacement, dismissal or delivery. Sheet changes are limited to shared native text/brand primitives.

**Tech stack:** Swift 5 mode, iOS 16 AVFoundation/UIKit/SwiftUI; Windows Python source regressions and tree-sitter. Apple compilation and camera runtime are unavailable. No commits.

- [x] Save all non-build iosApp files and hashes before edits in `iosApp/build/scanner-follow-up-2026-09-19/baseline` (100 files).
- [x] Add failing source regressions in `iosApp/Tests/test_scanner_follow_up.py`: no UI controller metadata conformance, serial configuration and delegate ownership, MainActor callback delivery, permission request identity checks, scene/disappearance/dismantle invalidation, subscription/sync contract, sheet scrolling/background-only safe-area, growing text and adaptive brand. Protect all baseline production files except scanner and native primitives.
- [x] Add `iosApp/Nimbo/NimboCameraLifecycle.swift`: cancellable request plus visibility/scene/finished policy; portable scenarios in `iosApp/Tests/CameraLifecycleTests.swift` for late permission, background/resume, duplicate delivery, dismantle, repeated update and cancellation.
- [x] Add `iosApp/Nimbo/NimboCameraCapture.swift`: private session, one serial queue, same-queue delegate, cancellation checks before configuration/start and on events, explicit MainActor event boundary. Session reference attachment to the preview occurs before first start; UI never configures session.
- [x] Modify `iosApp/Nimbo/NimboQrScannerView.swift`: sceneActive binding to controller; MainActor lifecycle only; no queue closure reads UIKit; preserve raw subscription callback and sync prefix check; stop on viewWillDisappear and dismantle; keep retry.
- [x] Modify `iosApp/Nimbo/NimboNativeDesign.swift`: uncompressed multiline notice/action text and horizontal-to-stacked cloud/wordmark. Review all native sheet paths; do not redesign dormant Home or change root/shared padding.
- [x] Run the new suite red then green, existing startup/phrase suite and general verifier; record source-only evidence, exact follow-up diff against its immutable baseline, Apple references and remaining runtime/compiler checks in the follow-up report.

Execution is inline as explicitly requested. Paths above are rooted at `C:/Users/Danila/AndroidStudioProjects/Nimbo/`.
