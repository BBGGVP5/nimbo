# Auto route stability — 2026-09-23

## Implemented

- Android service persists Auto intent and restores candidates from the selected subscription. A healthy verified node remains first after app/process restart or network handoff; a lower ping alone never switches it.
- The foreground service checks the active Xray route through its owned local proxy. Any valid HTTPS response resets the failure streak. A switch requires three consecutive complete failures, an available underlying network and at least 90 seconds on the route. Failed nodes are deprioritized during recovery. Re-tapping active Auto does not restart the tunnel.
- Android node-ping sweep waits for the previous isolated core process to retire within a bounded deadline, avoiding false `n/a` for later rows.
- iOS has a persistent Xray balancer within the Packet Tunnel, so the app need not remain open. Re-tapping active Auto does not reconnect. **Xray upstream `leastPing` chooses the lowest current observed delay without hysteresis**, so the iOS balancer is not yet a sticky failure-only failover policy. AWG/native-JSON servers are not in that pool.
- Redesigned home headers show the installed version; Android/iOS include allowlist-check entry points. Desktop header shows the version.

## Verification and remaining gates

- Android `:app:testDebugUnitTest :shared:desktopTest :app:assembleDebug` passed. Generated APKs are **debug-signed**, not the user's release-signed APK.
- Desktop frontend `npm run build` passed; this does not build the Tauri installer or validate the desktop Auto mode, which remains a one-time fastest-node action.
- Modified iOS Swift files passed tree-sitter syntax parsing. No Xcode compiler, signed IPA or physical iPhone test was available on this Windows host.
- Physical LTE bypass reliability, failover/no-flapping under real network changes, and current iOS balancer behavior still require device tests before release claims.
- Full redesign, native Mihomo paths, desktop background Auto and release packaging are separate unfinished gates; do not describe this as a complete 1.3.0 beta release.
