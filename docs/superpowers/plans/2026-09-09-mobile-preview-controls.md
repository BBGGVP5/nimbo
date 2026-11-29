# Mobile preview controls implementation plan

**Goal:** Refine the existing mobile preview with subscription ping/refresh, themed choice menus, relevant legacy settings and a fuller updates screen. Native clients remain untouched.

**Architecture:** Preserve Concept 06. Compose Concept 07 from its scoped fragment and app script, with an isolated controls extension. Use native disclosure/radio controls for themed choices and deterministic local asynchronous demo operations, never network requests.

**Sources inspected:** Android PingSettingsScreen.kt (TCP, GET, HEAD, strict HTTPS, ICMP, URL, timeout, display, proxy); shared NimboSettingsScreen.kt (iOS TCP/HTTP, URL, timeout, updates); NimboMiniApp.kt and XrayManager.kt (TLS fallback/provider precedence, MTU, sniffing). Release copy comes from RELEASE_NOTES_1.2.0_BETA5.md.

## Tasks
- [x] Add interaction checks in artifacts/ui-redesign/verify-controls.cjs: ping/refresh progress and unchanged selection, themed menu commit/Escape, URL validation, platform-specific settings and release information.
- [x] Create artifacts/ui-redesign/controls-extension.js and controls-extra.css; assemble controls-app.js and durable nimbo-mobile-controls.html without overwriting Concept 06.
- [x] Add per-subscription cancellable ping, refresh with busy states, automatic ping according to setting; keep connection/selection unchanged.
- [x] Replace all select popups with single-open native details/radio groups, Escape/outside close and focus restoration. Keep long options responsive.
- [x] Add platform-aware ping options, manual URL validation, timeout and display; TLS source and Android fallback; keep specialist tunnel switches under details.
- [x] Expand updates with installed version, channel, check state, platform release changes and demo-labelled file actions. Changing channel invalidates previous check.
- [x] Render using visualize/scripts/render.py; run new tests and Concept 06 regression against Concept 07. Inspect 320/360/736px in light and dark; inspect screenshots and record QA.

**Validation command:** Run the bundled Node executable against artifacts/ui-redesign/verify-controls.cjs and the adapted accordion regression. Expected: no page errors, no provider requests, no horizontal overflow, all assertions passed.

