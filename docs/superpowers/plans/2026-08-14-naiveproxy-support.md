# NaiveProxy Support Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Add first-class NaiveProxy nodes to Nimbo on Android, Windows, and Linux, including subscription parsing, native runtime startup, clean shutdown, user-facing protocol labels, and regression tests.

**Architecture:** Keep Xray as Nimbo's tunnel/routing core and run the official NaiveProxy executable as a supervised local sidecar. For a Naive node, Nimbo starts an authenticated HTTPS/QUIC NaiveProxy client on an ephemeral loopback SOCKS port, waits for readiness, and gives Xray a SOCKS outbound pointing at that port. The sidecar is stopped on retry, disconnect, service teardown, or startup failure; its remote endpoint is excluded from the Windows TUN route and the Android app UID is already excluded from its own VPN.

**Tech Stack:** Kotlin/Android VPN service, official NaiveProxy Android native binaries, Rust/Tauri desktop runtime, Xray JSON, serde/Gson, JUnit and Rust unit tests.

---

### Task 1: Extend the shared server models and link parsers

- [ ] Add Naive-specific username, password, transport, and transient local SOCKS port fields to Android `Server`.
- [ ] Parse `naive+https://` and `naive+quic://` links on Android without logging credentials.
- [ ] Add `NaiveConfig` and `Protocol::Naive` to the desktop subscription model.
- [ ] Add desktop parser support and aggregate-format detection for both Naive schemes.
- [ ] Add parser tests for escaped credentials, IPv6 endpoints, default ports, names, and invalid links.

### Task 2: Add supervised NaiveProxy runtime on Android

- [ ] Package the official arm64-v8a and armeabi-v7a NaiveProxy executables with version, SHA-256, source, and license notices.
- [ ] Add a `NaiveProxyManager` that chooses an ephemeral loopback port, writes a private config, starts the ABI-matching executable, waits for SOCKS readiness, and redacts secrets from errors.
- [ ] Start the sidecar before Xray for Naive nodes and pass the loopback SOCKS endpoint through a transient server copy.
- [ ] Stop the sidecar before retries, on verification failure, disconnect, network rebuild, and service destruction.
- [ ] Add unit tests for generated NaiveProxy JSON and credential-safe diagnostics.

### Task 3: Route Android Naive nodes through the local bridge

- [ ] Generate an Xray SOCKS outbound for Naive nodes instead of treating `naive` as an Xray-native protocol.
- [ ] Make auxiliary proxy testing use the same local bridge or return a clear unsupported-before-start state.
- [ ] Include Naive credentials and transport in selection/ping identity keys so distinct nodes never share cached state.
- [ ] Show `NaiveProxy · HTTPS` or `NaiveProxy · QUIC` in server cards and protocol summaries.

### Task 4: Add supervised NaiveProxy runtime on desktop

- [ ] Add runtime state for the NaiveProxy child process and include it in stop/cleanup/memory reporting.
- [ ] Resolve bundled/data-dir NaiveProxy binaries, download the official release for supported Windows/Linux architectures when missing, verify the pinned SHA-256, and mark Unix binaries executable.
- [ ] Write a private runtime config, start NaiveProxy before Xray, wait for its SOCKS listener, and retain the child only after the complete connection pipeline succeeds.
- [ ] Add the Naive endpoint to Windows TUN bypass routes and stop both processes if any later connection stage fails.
- [ ] Include NaiveProxy logs in diagnostics with userinfo redaction.

### Task 5: Generate desktop Xray bridge outbounds and package installers

- [ ] Generate an Xray SOCKS outbound for `Protocol::Naive` using the transient local port.
- [ ] Update endpoint extraction, fingerprinting, metadata, ping helpers, and exhaustive matches for the new protocol.
- [ ] Bundle NaiveProxy in Tauri Windows resources, custom installer payload/hooks, and Linux packages.
- [ ] Include the upstream Chromium-style BSD license and pinned runtime manifest in both distributions.

### Task 6: Verify both platforms

- [ ] Run Android parser/config unit tests and the debug unit-test suite.
- [ ] Run desktop subscription and Xray-config tests, then workspace `cargo check`.
- [ ] Inspect generated configs to confirm secrets never appear in UI logs and only private runtime files contain proxy credentials.
- [ ] Smoke-test connect, retry, server switch, disconnect, and app/service shutdown paths for leaked NaiveProxy processes.
