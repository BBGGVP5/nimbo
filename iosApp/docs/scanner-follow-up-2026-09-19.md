# iOS scanner / native-sheet bounded follow-up

## Scope and baseline

The user explicitly resumed this bounded iosApp-only follow-up after the earlier freeze. Before editing, **100 non-build files** were copied with SHA-256 hashes to `C:/Users/Danila/AndroidStudioProjects/Nimbo/iosApp/build/scanner-follow-up-2026-09-19/baseline/` and `baseline-sha256.json`. This baseline and the original redesign baseline were not reset or overwritten.

No shared Compose, VPN startup/controller, core, packet tunnel, signing, version, project configuration or Control Center file was modified. Version remains **1.3.0-beta.1 / 180**. No deploy, signing, publishing or commits. No Mihomo picker/support claim. No further slices started.

## Exact production changes (four files)

1. `C:/Users/Danila/AndroidStudioProjects/Nimbo/iosApp/Nimbo/NimboQrScannerView.swift` — modified. The controller/representable explicitly belong to MainActor; the controller no longer conforms to the metadata delegate or accesses session state from a background closure. Scene activity is forwarded without recreating the camera on every activation. Visibility, backgrounding, dismissal, retry replacement and dismantle invalidate requests; permission and event callbacks check identity before changing UI or starting capture. Accepted QR delivery finishes the lifecycle before invoking the existing callback, rejecting duplicate queued frames.
2. `C:/Users/Danila/AndroidStudioProjects/Nimbo/iosApp/Nimbo/NimboCameraCapture.swift` — new. A non-UI owner holds the private session, configuration state and metadata delegate on one serial queue. Configure/start/stop and delegate methods assert that queue. Configuration commits use `defer`; failed setup rolls back inputs/outputs. Cancellation is checked before configuration, before blocking start, after start and before event delivery. Queue cleanup retains the owner until stop completes. Only a Sendable event containing strings and a cancellation request crosses to the MainActor callback; no metadata/connection/UIKit object is sent in that callback.
3. `C:/Users/Danila/AndroidStudioProjects/Nimbo/iosApp/Nimbo/NimboCameraLifecycle.swift` — new. Portable visibility/scene/terminal state policy plus a lock-protected cancellation request. Repeated active updates do not issue duplicate permission/start requests; reappearance creates a new identity; finished/dismantled policies cannot restart.
4. `C:/Users/Danila/AndroidStudioProjects/Nimbo/iosApp/Nimbo/NimboNativeDesign.swift` — modified. Notice titles and action labels explicitly grow vertically rather than compress multiline text. The cloud/wordmark uses horizontal-to-stacked `ViewThatFits` fallback at large text/narrow widths. No typography scaling cap, native padding, root navigation or full dormant-Home composition was introduced or changed.

### Preserved QR contract and concurrency boundaries

Subscription payloads are passed unchanged to the existing importer; sync retains exactly the `nimbo-sync://` prefix check. Invalid sync QR stays in the scanner with its existing error. Empty metadata is ignored. Retry still creates a replacement controller. No QR payload is logged, normalized or parsed differently.

iOS's permission alert itself cannot be cancelled. The fix cancels admission of its result: a late answer for a dismissed/backgrounded/replaced request cannot start capture or publish an error. A blocking `startRunning()` already in progress cannot be interrupted; cancellation causes a stop when it returns, and suppresses stale delivery. This is not a guarantee of instantaneous hardware shutdown.

The preview layer is created/attached on MainActor before the first start; only its session reference is attached there. Session configuration, running-state access and metadata handling belong to the serial queue; preview geometry/orientation remains UI-owned. The capture owner uses a documented **`@unchecked Sendable` GCD ownership invariant**, not compiler-proven actor isolation. The cancellation request's only mutable field is lock-protected. No `@preconcurrency` suppression was added to hide the original UIKit/delegate violation. Apple SDK typechecking and Thread Sanitizer remain required.

## Native-sheet review

Reviewed About, Diagnostics, Readiness (both root sheet and diagnostics navigation), Profile info, Profiles/import, Sync, update download and QR sheets. All native content paths use the scrolling `NimboPage`; safe-area ignoring is confined to background colors, not interactive/text content. No fixed-height sheet detents or text rows restrict these screens. Keyboard-aware scroll behavior remains intact; About metadata already has a stacked fallback. The fixed 280pt camera preview is non-text content inside the scroll view, not a fixed-height sheet.

The concrete composition changes are the shared notice/action vertical growth and stacked wordmark described above. No additional clear safe-area source violation was found, so no speculative root/shared inset adjustment was made. This is **source review, not measured layout or screenshot validation**. The active Home is main-owned shared Compose; the dormant native Home remains different from the current 118/132 centered unboxed hero preview and was not redesigned to copy it.

## Verification actually performed

Commands from `C:/Users/Danila/AndroidStudioProjects/Nimbo/`:

```powershell
python iosApp/Tests/test_scanner_follow_up.py
python iosApp/Tests/test_vpn_startup_contracts.py
python iosApp/Tools/verify-universal-redesign.py
```

- **11/11 new structural source tests passed.** The suite was run before implementation and failed (8 failures + 1 missing-branch error), then passed after implementation. Coverage includes queue/controller separation, callback admission/cancellation, unchanged payload rules, single delivery, all eight sheet paths, vertical text fallback, baseline integrity and exact production scope. Swift syntax is parsed for both new helpers, scanner, primitives and portable tests.
- **13/13 existing startup/phrase source regressions passed.** `VpnController.swift`, its startup policy and tests remain byte-identical to this follow-up baseline; no further VPN fix was made.
- **93/93 general redesign source checks passed**, with **two inherited parser limitations**, no additional parse errors. The aggregate inventory is now **24 changed production files against the original redesign baseline**; this follow-up itself has only the four production files above. Existing Control Center cloud, asset/target declarations and signing-error fix checks remain covered, not newly modified.
- **Six portable Swift lifecycle scenarios supplied but NOT executed**: permission after dismissal, background/resume, duplicate delivery, terminal dismantle, repeated active update, and cancellation before queued start. Their source parses; that is not a Swift execution result.
- **No `swift`, `swiftc` or `xcodebuild` available on this Windows host.** No Apple compile, Swift typecheck, camera/device test, simulator run, native screenshot or Thread Sanitizer result is claimed.

Evidence is under `C:/Users/Danila/AndroidStudioProjects/Nimbo/iosApp/build/scanner-follow-up-2026-09-19/`: red/green source logs, final verification summary/logs, toolchain availability, follow-up file hashes, unified diff and artifact inventory. The immutable baseline protects all unrelated production files, including project/signing settings and the previous VPN fix.

## Remaining Mac/device checks

Compile the existing app/extension targets with Xcode 26, including the new helper files (the unchanged XcodeGen target includes the Nimbo source directory). Run the portable tests using the command in their header. Validate SDK Sendable annotations, preview-session handoff and the manual GCD ownership invariant; existing deployment-compatible `videoOrientation` calls remain deprecated and can warn.

On an iPhone test grant/deny, dismiss before permission response, fast retry/replacement, Settings return after permission changes, background/foreground, interactive-dismiss cancellation, duplicate QR frames, invalid sync then valid sync QR, raw subscription import and camera unavailability. Verify capture stops after dismissal and no stale scan/error reaches another screen. Use Thread Sanitizer for the camera lifecycle where supported.

Render all reviewed sheets at 320pt/portrait/landscape/iPad, light/dark, app scale 0.85–1.25 and accessibility XXXL; verify multiline buttons, long notices, wordmark fallback, scrolling above the keyboard, safe areas and VoiceOver. None of these rendered/device checks was performed here. Actual shared Home preview parity remains with main's shared-screen tests.

## Exact supporting changes

- New `C:/Users/Danila/AndroidStudioProjects/Nimbo/iosApp/Tests/test_scanner_follow_up.py`.
- New `C:/Users/Danila/AndroidStudioProjects/Nimbo/iosApp/Tests/CameraLifecycleTests.swift`.
- New `C:/Users/Danila/AndroidStudioProjects/Nimbo/iosApp/docs/superpowers/plans/2026-09-19-scanner-follow-up.md`.
- New `C:/Users/Danila/AndroidStudioProjects/Nimbo/iosApp/docs/scanner-follow-up-2026-09-19.md` (this report).
- Updated `C:/Users/Danila/AndroidStudioProjects/Nimbo/iosApp/docs/universal-redesign-2026-09-19.md` with a historical/follow-up cross-reference; original verification claims remain distinguished from this follow-up.

## Apple primary references checked

- [AVCaptureSession](https://developer.apple.com/documentation/avfoundation/avcapturesession?language=objc) — blocking start belongs off the main queue.
- [Metadata delegate queue](https://developer.apple.com/documentation/avfoundation/avcapturemetadataoutput/setmetadataobjectsdelegate(_:queue:)) — callbacks execute on the supplied serial queue.
- [Camera permission callback](https://developer.apple.com/documentation/avfoundation/avcapturedevice/requestaccess(for:completionhandler:)) — UI work must return to main/MainActor.
- [ViewThatFits](https://developer.apple.com/documentation/swiftui/viewthatfits) — chooses the first candidate whose ideal size fits the constrained axis.
