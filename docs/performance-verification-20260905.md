# Performance pass — 5 September 2026

## Scope

Reduce redundant UI work, not VPN work. Native engines, packet tunnel, foreground service, network reconnect/watchdogs, discovery listeners and periodic sync intervals are unchanged. No reduction of actual traffic accounting and no new OS battery exemptions.

Source backups: `C:/Users/Danila/AndroidStudioProjects/Nimbo-backups/performance-20260905/mobile-before.zip` and `desktop-before.zip`. These preserve the files as they were immediately before this pass.

### Android

- Ten StateFlow consumers in `NimboMiniApp.kt` now use lifecycle-aware collection.
- Speed and memory charts, both per-app traffic monitor loops and the per-app detail chart stop sampling when the activity is below STARTED; they resume while visible. Per-app rate baselines restart on resume, avoiding interpreting the whole background interval as a one-second spike. Global VPN counters remain service-owned and unchanged.
- `UpdateWorker`, `SubscriptionUpdateWorker` and `CrossSyncPeriodicWorker` propagate coroutine cancellation and check cancellation around requests. A cancelled worker no longer treats cancellation as a normal failed update and proceeds to the next item.
- Subscription success timestamps, intervals and theme updates are staged until results can be saved. If the VPN connects during loading, the worker stops issuing further subscription requests and discards its pending result. The existing final VPN/notification checks remain. Network operations already in flight cannot be guaranteed to abort instantly if their library uses blocking I/O.

### iOS

- `RootView.swift` replaces a repeating Timer plus unstructured per-tick tasks with SwiftUI `.task(id:)` and sequential awaited telemetry requests.
- The task only runs for an active scene with a connected VPN. A shared in-flight guard covers scene transitions; cancelled requests cannot publish late metrics.
- `VpnController.swift`, status polling, traffic recovery and the PacketTunnel extension are untouched.

### Desktop

- `apps/ui/src/lib/visiblePolling.ts` manages UI-only polling: no timers while `document.visibilityState` is hidden, immediate refresh when shown, next tick after the previous request finishes, cleanup on unmount.
- Applied to Home memory/elapsed display, active connections and tunnel logs. Manual log refresh shares the pending request instead of duplicating it.
- Unchanged log snapshots preserve list identity, so they do not trigger filtering and auto-scroll again. Hidden/disposed screens reject late telemetry results.
- Main application background scheduling, sleep/wake reconnect and Rust services are untouched. Window hiding behavior still needs verification in packaged WebView2/WebKit on actual Windows/Linux systems.

## Automated verification

Commands (from the respective project roots):

```powershell
.\gradlew.bat :app:testDebugUnitTest :app:assembleDebug :shared:desktopTest '-Pkotlin.compiler.execution.strategy=in-process' --console=plain
```

```text
npm run test:performance
npm run build
```

- Desktop poller: six passing Node tests covering hidden launch, resume, no overlap across visibility changes, hidden request completion, exceptions and disposal.
- Desktop TypeScript/Vite build succeeded. This is a UI build, not a newly packaged installer.
- Final Android build: BUILD SUCCESSFUL, including three debug APK variants. Android unit tests: 323, zero failures/errors. Shared Compose tests: 27, zero failures/errors (Gradle reused up-to-date results; shared source was not changed in this pass).
- Swift changes were source-reviewed only: no native iOS compilation or device claim on this Windows host.

## Device verification still required

1. Connect and verify traffic; hide/lock for several minutes. VPN must remain connected and counters must include background traffic.
2. Return to each monitoring page; values should resume without concurrent requests or artificial rate spikes.
3. Switch Wi-Fi/mobile network, temporarily lose the network, then restore it. Existing reconnect should behave identically.
4. Manually disconnect while hidden, then return: the app must not reconnect because of UI telemetry.
5. Cancel a subscription worker during a request and retry; discarded results must not advance its last-success timestamp. Start VPN during a multi-profile refresh: subsequent profile requests/notifications must be suppressed.
6. On desktop, rapidly hide/show the window and switch pages during slow IPC; check manual refresh and log clearing too.

No CPU, frame-time or battery percentage improvement is claimed without profiling on a real device.

## API references checked

- [Android lifecycle-aware UI collection](https://developer.android.com/topic/libraries/architecture/lifecycle)
- [SwiftUI task identity and cancellation](https://developer.apple.com/documentation/swiftui/view/task(id:priority:_:))
