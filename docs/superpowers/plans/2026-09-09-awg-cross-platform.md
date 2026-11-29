# AmneziaWG 3.1 cross-platform implementation plan

**Goal:** Add real AWG 3.1 engines to desktop and iOS without replacing Android's already verified 3.1 core; prepare a separate monochrome icon concept.

**Architecture:** A pinned common Go module parses and validates single-peer AWG configuration, owns an in-process AWG netstack, and exposes authenticated loopback SOCKS5 TCP/UDP. Desktop owns a child process; iOS compiles it into the same Go archive as libXray, avoiding duplicate Go runtimes. Existing Xray TUN/routing feeds the AWG SOCKS egress. No credentials on command lines or logs; teardown follows owner lifecycle.

**Tech Stack:** Go/AmneziaWG netstack, Rust/Tauri, Swift/NetworkExtension, Xray, macOS XCFramework build.

## Ownership and execution
- Main: tools/native/awg-core, native cross-compiles, runtime tests and integration review; monochrome icon preview.
- Desktop agent: C:/Users/Danila/Desktop/nimbo-app-main (model/import/parser, sidecar lifecycle/outbound, routing, resources, tests).
- iOS agent: iosApp, scripts/ci, iOS workflow, shared iOS dispatch if needed (staging, tunnel, unified native build).

## Steps
- [ ] Implement strict INI parser: require one interface and peer, keys of 32 bytes, valid endpoint/addresses/allowed prefixes, bounded AWG parameters, no arbitrary UAPI injection. Add table tests for malformed inputs and IPv6.
- [ ] Implement netstack runtime: resolve outer endpoint before tunnel operation, configure UAPI from allowlisted fields, localhost-only SOCKS listener with required authentication, TCP/UDP relays, deadlines/cancellation, idempotent close. Test auth/UDP frames/lifecycle locally.
- [ ] Build CLI: stdin JSON config/readiness response, exit on stdin EOF; crosscompile Windows amd64/386/arm64 and Linux amd64/arm64. Verify module build info and hashes.
- [ ] Integrate desktop parser/runtime into real connect/disconnect paths, configure authenticated Xray SOCKS outbound, preserve endpoint bypass, package verified binaries.
- [ ] Integrate iOS raw AWG staging and unified Go archive build, native start/stop with safe rollback, connect authenticated Xray outbound. Verify Swift/build contracts and macOS build if accessible.
- [ ] Review worker changes and run tests. Distinguish compiled/tested code from real-device VPN tests; never claim physical traffic or IPA compilation without evidence.
- [x] Generate monochrome cloud/n identity preview separately, do not overwrite app icons without approval.

**Checks:** go test ./..., go vet ./..., Go race tests if available; desktop cargo tests/check and UI tests; iOS source/build-contract tests and available CI build. Physical AWG endpoint not provided: no public VPN claims and no production connection attempts.
