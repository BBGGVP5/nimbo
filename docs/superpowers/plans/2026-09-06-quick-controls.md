# Quick controls and background readiness Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task. This skill is unavailable here; execute inline with explicit verification checkpoints.

**Goal:** Add a background health centre and better Android tile, IPA readiness and Shortcuts/Control Center actions, a useful tray flyout and safe wake recovery.

**Architecture:** Extend existing platform entry points rather than adding competing controllers. Readiness is observational until the user explicitly requests VPN setup. Recovery has a single native owner and is cancelled by manual connection changes.

**Tech Stack:** Android Compose/lifecycle/WorkManager, SwiftUI/AppIntents/NetworkExtension, React/Tauri/Rust.

## Files and task boundaries

Mobile paths relative to `C:/Users/Danila/AndroidStudioProjects/Nimbo`; desktop paths relative to `C:/Users/Danila/Desktop/nimbo-app-main`.

- [x] Backup source before changes in `Nimbo-backups/quick-controls-20260906`.
- [x] Android health: create `app/src/main/java/com/danila/nimbo/ui/screens/BackgroundHealthPanel.kt`; add an entry in `NimboMiniApp.kt`. Show notification/battery/standby state and recent worker runs, refresh after returning from system settings. Explain battery optimization without declaring it a failure. Use existing themed panels and user-triggered settings intents.
- [x] Record worker execution through `utils/BackgroundWorkHistory.kt` from `network/UpdateWorker.kt`, `service/SubscriptionUpdateWorker.kt`, `sync/CrossSyncPeriodicWorker.kt`; retain bounded timestamps/status, no secret URLs. Cancellation remains cancellation.
- [x] Android tile: update `service/VpnQuickSettingsTileService.kt` to observe snapshot state instead of 500 ms polling; cancel old observer before restart, localize subtitle, show recovery/error, honour unlock before control. Expose quick server selection from tile preferences using a user-facing Activity exported only to support the system preferences entry and existing QuickConnectActivity. Reuse pinned-server keys.
- [x] iOS readiness: add `iosApp/Nimbo/ReadinessView.swift` and expose via `DiagnosticsView.swift`; check embedded tunnel executable/identifier, provisioning evidence, staged configuration and system manager. Missing mobileprovision is unknown, not proof of failure. App Groups are optional because configData uses providerConfiguration. Explicit setup button may call prepare; automatic checks cannot start a tunnel.
- [x] iOS control: add `iosApp/Shared/NimboTunnelControl.swift` with exact manager ownership selection; connect/disconnect only Nimbo, reject missing/empty configuration, clear on-demand on explicit stop. Use from widget and `iosApp/Nimbo/NimboAppIntents.swift`; register AppShortcutsProvider for connect/disconnect/status. Include helper/constants in widget target in `iosApp/project.yml`. No fixed Team ID or automatic certificate changes.
- [x] Desktop recovery: remove JS reconnect timer from `apps/ui/src/App.tsx`; native `commands.rs`/`lib.rs` own wake detection. Guard retries using user-intent generation and active server checks, delay to allow the network to recover, bound retries, log progress. Add pure-policy tests for user disconnect, server change, duplicate wake and exhausted attempts. Never reinterpret manual disconnect as failure.
- [x] Tray: extend `apps/ui/src/tray-menu/TrayMenu.tsx`/`tray-menu.css` and native `tray.rs` with compact favorites (existing localStorage), persistent current-session error, open logs action and explicit disconnect. Keep existing styles and keyboard focus. Existing disconnect is the pause-without-auto-resume action; do not silently schedule reconnection.

## Implementation invariants

```text
user connect/disconnect -> generation += 1
wake ticket = { generation, serverId }
before each recovery attempt:
  if current generation != ticket generation: cancel
  if current selected server != ticket server: cancel
  if retry budget exhausted: stop and log
```

```swift
managers.first {
    ($0.protocolConfiguration as? NETunnelProviderProtocol)?
        .providerBundleIdentifier == NimboConstants.packetTunnelBundleIdentifier
}
```

## Verification

- [x] Write policy tests before implementation; run failing tests, then make them pass. Existing Android and Rust tests remain regression coverage.
- [x] Android: `./gradlew.bat :app:testDebugUnitTest :app:assembleDebug -Pkotlin.compiler.execution.strategy=in-process --console=plain`.
- [x] Desktop: `npm run test:performance`, `npm run build`, Rust tests/check for changed native module; preview tray with mock fixture without touching a real VPN.
- [x] iOS: inspect Swift API availability and target membership, validate project configuration. Native Xcode build/device behavior must remain explicitly unverified on Windows.
- [x] Record implemented features and remaining native/device checks in `docs/quick-controls-verification.md`; no GitHub publication requested.

Completion means implementation and the listed local checks, not device certification. iOS native build and physical wake/Doze checks remain pending as detailed in `docs/quick-controls-verification.md`.
