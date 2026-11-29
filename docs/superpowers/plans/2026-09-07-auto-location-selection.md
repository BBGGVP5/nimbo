# Automatic location selection implementation plan

**Goal:** Open Nimbo on tile long press; make Auto connect only after verifying the candidate tunnel and move past unusable LTE bypass servers.

**Architecture:** Keep tunnel ownership inside MyVpnService. Pass an explicit list of candidate selection keys from the visible server list through the existing VPN permission flow. Rank candidates with a pure policy, then verify actual proxied HTTPS requests within the connection cycle; expose observable progress to Compose. Manual connections keep their existing verification behavior.

**Tech Stack:** Kotlin, Android TileService/VpnService, Compose, JUnit, Gradle.

## Tasks

- [x] Move QS_TILE_PREFERENCES + DEFAULT to MainActivity; remove it from QuickControlsActivity. Verify with assembleDebug and merged manifest.
- [ ] Add AutoSelectionPolicy and tests: invalid pings last, no balancers, stable full selection identity, LTE bypass priority when restrictions are detected, two independent successful service requests required. A fast server with all failed HTTPS checks must be rejected.
- [ ] Add explicit onAutoConnect callback to MainScreen and NimboMiniApp; MainActivity carries candidate keys through VPN consent into MyVpnService's connect intent. Auto bypasses the ordinary ping chooser and does not claim a winner before verification.
- [ ] MyVpnService orders only requested candidates, tries each once under the existing total deadline, and verifies HTTPS through LocalProxyConfig before reporting connected. Reject unreachable candidates; keep progress and terminal outcome in VpnManager. Manual selection clears Auto state. Stop cancels the cycle.
- [ ] Replace the fixed-height Auto row with an adaptive card: purpose, current candidate/attempt count, progress, cancel, confirmed result or clear failure, repeat action. Keep existing colors/shapes and Russian/English text.
- [ ] Run `./gradlew.bat :app:testDebugUnitTest :app:assembleDebug --console=plain`. Inspect compiled manifest and available emulator/device. Real LTE white-list behavior requires the user's network and subscription; report this verification limit.

## Regression cases

1. Candidate 3 has a lower TCP ping but zero HTTPS responses; candidate 2 has two independent successful responses: only candidate 2 is accepted.
2. One reachable endpoint is insufficient; complete failure cannot be labelled connected by Auto.
3. Invalid/unknown pings and UDP candidates are still eligible after candidates with measured latency; TCP failure alone cannot discard them.
4. Different TLS/transport routes sharing a host retain separate selection keys.
5. Cancel, manual switch, consent denial and exhausted budget leave no spinning Auto card.
6. At large text scale, Auto status wraps without overlapping controls.
