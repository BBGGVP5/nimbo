# Universal Nimbo preview Implementation Plan

**Goal:** Deliver visible, interactive previews for universal Android/iOS and a complete desktop redesign. Keep stable1.2.0 old design untouched.

**Architecture:** Self-contained HTML/CSS/JS under `artifacts/design-preview/universal-v2`, deterministic demo data only, no VPN/subscription requests. Shared navigation/content model with platform-specific layout; iOS frosted floating navigation and sheets only. Dark monochrome default plus light theme/accent choices.

**Tech Stack:** Browser-native HTML, CSS, JavaScript, local Playwright screenshots/tests.

- [x] Create `index.html`, `style.css`, `app.js`: desktop sidebar and compact adaptive main content; mobile floating nav, connect button, folded subscriptions, separate provider info.
- [x] Wire Home, Profiles, Activity, Settings, per-subscription expand/info/ping/update, server selection, connection demo and conditional memory charts.
- [x] Add settings subpages for ping (Nimbo first + TCP/GET/HEAD/ICMP/Strict), timeout seconds, TLS, updates, appearance/button style; custom styled dialogs, no native select popups.
- [x] Use only invented provider/server/account data; display persistent prototype/demo notice outside app frame.
- [x] Serve locally, test navigation/actions/overflow at320/390/desktop widths and reduced-motion. Capture actual browser mobile pair and desktop images, inspect before delivery.
- [x] Open preview in Codex and embed screenshots. Do not ship preview into1.2.0 or claim real VPN behavior.

Verified with local headless Chromium: no page errors or horizontal overflows; desktop subscription accordion/search/server selection, separate provider-info dialog, six ping methods, manual seconds, custom picker, idle memory hidden, Android/iOS navigation and button variant. Screenshots inspected, finite animations fast-forwarded during capture. This is an interactive demo, not native iOS Liquid Glass or a working VPN.
