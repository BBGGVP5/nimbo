# Persistent Auto Routing and Redesign Implementation Plan

> **For agentic workers:** implement each checked task against the current source and verify its observable behavior before moving on.

**Goal:** Keep Auto selected across node changes, show the installed version in the redesigned header, expose allowlist diagnostics, and reduce false negative bypass checks without claiming network success from a TCP handshake.

**Architecture:** The VPN service owns Auto state and health decisions; the UI only requests and displays them. A core session and source profile identify candidates. Health probes use the running tunnel and react to network changes with bounded retries and cooldown. Existing Xray/AWG and Mihomo admission gates remain explicit.

**Tech Stack:** Android Kotlin/Compose, iOS Swift/Compose, desktop React/Tauri, Go native helper.

---

## Task 1: Observable Auto policy

**Files:** `app/src/main/java/com/danila/nimbo/vpn/AutoSelectionPolicy.kt`, `app/src/test/java/com/danila/nimbo/vpn/AutoSelectionPolicyTest.kt`

- [ ] Add a pure decision that preserves the current route on inconclusive probes, switches after repeated confirmed failures, and applies cooldown to the failed route.
- [ ] Test one blocked control endpoint, an inconclusive probe, two failures, and a recovered candidate. Run `:app:testDebugUnitTest --tests '*AutoSelectionPolicyTest'`.

## Task 2: Service owned persistent Auto

**Files:** `app/src/main/java/com/danila/nimbo/vpn/MyVpnService.kt`, `app/src/main/java/com/danila/nimbo/utils/PreferencesManager.kt`

- [ ] Persist Auto preference and its subscription identity when the user selects Auto; clear on explicit server choice and manual disconnect.
- [ ] Restore from the saved subscription after process restart. Do not serialize node credentials in the Auto marker.
- [ ] Probe the active route while connected. Confirm a failure twice, only with a usable underlying network, then choose a different candidate through the existing serialized switch path.
- [ ] Test policy and lifecycle without changing host VPN or routes.

## Task 3: Redesign controls

**Files:** `shared/src/commonMain/kotlin/com/danila/nimbo/shared/ui/NimboHomeScreen.kt`, `shared/src/commonMain/kotlin/com/danila/nimbo/shared/ui/NimboProfilesScreen.kt`, `shared/src/commonMain/kotlin/com/danila/nimbo/shared/ui/NimboSettingsScreen.kt`, `apps/ui/src/App.tsx`, `apps/ui/src/styles.css`

- [ ] Display `state.appVersion` / `APP_VERSION` next to the brand without squeezing narrow layouts.
- [ ] Show selected Auto as a persistent mode and its current underlying node, not as a one time command.
- [ ] Give the allowlist check an actual route on every supported platform; avoid a dead control.
- [ ] Run shared UI, desktop frontend, and platform source tests.

## Task 4: Bypass and ping investigation

**Files:** `app/src/main/java/com/danila/nimbo/vpn/AutoSelectionProbe.kt`, `app/src/main/java/com/danila/nimbo/network/NimboNodePing.kt`, platform probe equivalents and tests.

- [ ] Capture safe phase/result diagnostics for a failed bypass without logging credentials or subscription URLs.
- [ ] Distinguish endpoint blocking, tunnel start failure, timeout, and route change; rank on measured tunnel results only.
- [ ] Verify on a real LTE device and a representative subscription before claiming parity with another client.

## Task 5: Packaging gates

- [ ] Build Android debug and desktop production package after code gates pass; use the user's release key only through their existing Android Studio process.
- [ ] Run iOS compilation on a verified Mac before claiming an IPA. Keep an unsigned/re-signable artifact distinct from an installed app.
- [ ] Publish only when all required builds and user-facing changes are verified.
