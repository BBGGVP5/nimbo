# Mihomo profile card and Nimbo Ping integration

**Goal:** Make the whole Mihomo subscription tile expand/collapse its full description, display one clear ping action, and measure Mihomo outbounds with Nimbo Ping semantics without changing VPN state.

**Architecture:** Separate tile expansion from explicit subscription switching. Preserve full parent announcement with scrollable bounded content. Run Mihomo diagnostics in the existing `:nimbo_ping` isolated service using the selected Nimbo Ping URL/timeout, GET semantics, physical network binding and the native one-shot outbound. Keep provider/group entries explicitly unavailable until a compatible diagnostic graph exists; do not report them as failed nodes. Existing live Mihomo URLTest remains a separate action if needed.

- [x] Add native GET/status tests; verify no VPN generation/session changes in host tests. Android device instrumentation remains unrun per user request.
- [x] Add a Mihomo mode to isolated Nimbo Ping service and client, bounded source transfer/cancellation and no credential logging.
- [x] Wire selected Ping URL/timeout into Mihomo Profiles, fix status accounting and expose only one prominent Ping button.
- [x] Make entire subscription tile expand/collapse, show complete announcement; make subscription switching an explicit action.
- [x] Build native AAR/APK, run tests and verify packaging/signature. Do not install on device. Runtime behavior remains unverified on a device.
