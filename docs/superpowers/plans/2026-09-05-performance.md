# Foreground telemetry and cooperative background work Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [x]`) syntax for tracking.

**Goal:** Reduce unnecessary UI polling and cancel obsolete background work without changing VPN lifetime, reconnect or transfer accounting.

**Architecture:** UI consumers follow window/activity visibility; telemetry requests run sequentially. Native tunnel and network recovery remain independent. Cancellation propagates through Android workers instead of being treated as a network failure.

**Tech Stack:** Kotlin/Compose lifecycle, SwiftUI structured concurrency, React/TypeScript, Node test runner.

Execution is inline: execution subskills are not installed. Existing source roots are unversioned, so backups replace commit checkpoints. No release publication or core changes in this pass.

## 1. Backup and boundary

- [x] Archive touched mobile and desktop files in `C:/Users/Danila/AndroidStudioProjects/Nimbo-backups/performance-20260905/` before editing.
- [x] Preserve VPN services, watchdog timeouts, reconnect loops, native accounting, discovery servers and scheduling intervals.

## 2. Desktop visible, sequential polling

Files under `C:/Users/Danila/Desktop/nimbo-app-main/apps/ui/`:
- Create `src/lib/visiblePolling.ts`: `startVisiblePolling(task: () => Promise<void> | void, intervalMs: number)` returns disposal callback. Read visibility, invoke immediately when visible, set next timeout only after task settles, cancel pending timeout when hidden, remove listener on disposal. In-flight tasks are not duplicated when visibility changes.
- Create `tests/visiblePolling.test.mjs`: transpile helper with installed TypeScript; fake document and timers in isolated Node VM.
- Modify `src/pages/Home.tsx`, `src/pages/Connections.tsx`, `src/pages/TunnelLogs.tsx`: replace UI-only intervals; retain late-response/disposal guards and manual actions.

- [x] Write tests before helper: hidden launch calls=0; visible launch calls=1; unresolved task plus visibility toggles keeps calls=1; resolved task schedules one timeout; disposal leaves zero timers/listeners; thrown task can poll again.

```js
assert.equal(calls, 1);
await flushPromises();
assert.equal(timers.size, 1);
dispose();
assert.equal(timers.size, 0);
```

- [x] Run `node --test tests/visiblePolling.test.mjs`; expect missing helper failure initially.
- [x] Implement sequential scheduling and use returned cleanup in effects:

```ts
const stop = startVisiblePolling(loadMemory, 2000);
return () => { cancelled = true; stop(); };
```

- [x] Run Node tests and `npm run build`; expect success.

## 3. Android lifecycle consumers and cancellation

Files under `C:/Users/Danila/AndroidStudioProjects/Nimbo/`:
- `app/build.gradle.kts`: explicit lifecycle-runtime-compose dependency, matching existing 2.10.0 lifecycle.
- `app/src/main/java/com/danila/nimbo/ui/screens/NimboMiniApp.kt`: replace StateFlow `collectAsState()` with `collectAsStateWithLifecycle()`. Wrap speed/memory sampling in STARTED lifecycle without changing service producers.

```kotlin
val lifecycle = LocalLifecycleOwner.current.lifecycle
LaunchedEffect(active, lifecycle) {
    if (!active) return@LaunchedEffect
    lifecycle.repeatOnLifecycle(Lifecycle.State.STARTED) {
        while (true) { sample(); delay(1000) }
    }
}
```

- `app/src/main/java/com/danila/nimbo/network/UpdateWorker.kt`
- `app/src/main/java/com/danila/nimbo/service/SubscriptionUpdateWorker.kt`
- `app/src/main/java/com/danila/nimbo/sync/CrossSyncPeriodicWorker.kt`

- [x] Preserve cancellation before broad exception handlers and check activity before/after network calls and before committing results:

```kotlin
currentCoroutineContext().ensureActive()
// existing request / processing
// in each suspending worker catch boundary:
catch (cancelled: CancellationException) { throw cancelled }
```

- [x] Run `./gradlew.bat :app:testDebugUnitTest :app:assembleDebug -Pkotlin.compiler.execution.strategy=in-process --console=plain`; expect successful Android compilation and existing regression tests.

## 4. iOS structured UI metrics

File `C:/Users/Danila/AndroidStudioProjects/Nimbo/iosApp/Nimbo/RootView.swift`:
- [x] Replace timer publisher with a task keyed on active scene plus connected VPN; sequentially await telemetry and cancellable sleep. Guard old in-flight requests across visibility changes and discard late results.

```swift
.task(id: shouldPollMetrics) {
    guard shouldPollMetrics else { return }
    while !Task.isCancelled {
        await publishMetrics()
        do { try await Task.sleep(nanoseconds: 1_000_000_000) }
        catch { return }
    }
}
```

- [x] Keep connection manager, packet tunnel, status transitions and traffic recovery untouched. Review actor isolation and guards; native iOS build requires macOS/Xcode and is not claimed from Windows.

## 5. Verification and handoff

- [x] Record results in `C:/Users/Danila/AndroidStudioProjects/Nimbo/docs/performance-verification-20260905.md`.
- [x] Re-run shared tests and inspect changed files; list exact scope and remaining device QA: connect, hide/lock, restore, lose/recover network, manual disconnect. Do not claim measured CPU/battery savings or tested real-device tunnel behavior without measurement.

Completion: Android build and 323 tests passed; shared 27 tests remain passing/up-to-date; desktop six poller tests and production UI build passed. iOS reviewed only, native build and device networking remain unverified. Also included lifecycle gating of the three existing Android per-app monitoring loops and staged subscription success metadata to avoid marking a discarded update successful.
