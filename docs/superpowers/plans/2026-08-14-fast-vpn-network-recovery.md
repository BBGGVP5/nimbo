# Fast VPN Network Recovery Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Make Android VPN recovery react quickly and reliably to network loss and Wi-Fi/mobile handoffs without spending several seconds on a non-blocking external health check.

**Architecture:** Keep `VpnRecoveryPolicy` as the single state machine for retry decisions. Distinguish a user-initiated connection from an automatic recovery attempt inside `MyVpnService`: both require a live core and an underlying network, while recovery accepts the restored tunnel immediately and performs the external HTTPS probe as best-effort diagnostics. Reset exponential backoff when the physical network returns so an old outage cannot leave the user waiting at the 30-second retry tier.

**Tech Stack:** Kotlin, Android `VpnService`, coroutines, JUnit 4, Gradle.

---

### Task 1: Reset recovery state when connectivity returns

**Files:**
- Modify: `app/src/main/java/com/danila/nimbo/vpn/VpnRecoveryPolicy.kt`
- Modify: `app/src/test/java/com/danila/nimbo/vpn/VpnRecoveryPolicyTest.kt`

- [x] Add a failing state-machine test that reaches a high retry count, loses the physical network, regains it, and expects an immediate start with retry attempt zero.
- [x] Update the `NetworkChanged(true)` transition to clear the stale retry counter before starting recovery.
- [x] Run `./gradlew testDebugUnitTest --tests com.danila.nimbo.vpn.VpnRecoveryPolicyTest`.

### Task 2: Add a fast recovery connection path

**Files:**
- Modify: `app/src/main/java/com/danila/nimbo/vpn/MyVpnService.kt`
- Modify: `app/src/main/java/com/danila/nimbo/vpn/TunnelHealthPolicy.kt`
- Modify: `app/src/test/java/com/danila/nimbo/vpn/TunnelHealthPolicyTest.kt`

- [x] Pass an explicit `recoveryMode` flag from `startRecoveryConnection()` through candidate startup and tunnel verification.
- [x] Reduce network callback debounce and handoff settling delays while preserving cancellation of stale jobs.
- [x] Let recovery proceed as soon as an internet-capable, non-captive physical network is present instead of waiting for Android validation.
- [x] Keep core and underlying-network checks mandatory; run the HTTPS probe in the background during recovery so it cannot delay reconnection.
- [x] Keep one short blocking probe for a normal user-initiated connection and remove the redundant retry that could not change acceptance.
- [x] Add policy tests for the shorter probe budget and recovery behavior.

### Task 3: Verify regressions and diagnostics

**Files:**
- Verify: `app/src/main/java/com/danila/nimbo/vpn/MyVpnService.kt`
- Verify: `app/src/test/java/com/danila/nimbo/vpn/ConnectionAttemptPolicyTest.kt`
- Verify: `app/src/test/java/com/danila/nimbo/vpn/TunnelHealthPolicyTest.kt`
- Verify: `app/src/test/java/com/danila/nimbo/vpn/VpnRecoveryPolicyTest.kt`

- [x] Ensure recovery logs distinguish immediate tunnel readiness from the later diagnostic HTTPS result.
- [x] Run the targeted VPN policy test suite.
- [x] Run `./gradlew testDebugUnitTest` and compile the Android debug sources.
