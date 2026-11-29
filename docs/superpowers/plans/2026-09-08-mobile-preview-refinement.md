# Mobile preview refinement implementation plan

**Goal:** Extend the approved circular-button mobile preview without changing its olive palette, native app assets, or production behavior.

**Architecture:** Retain the Concept 02 visual shell; keep subscriptions, parsed response metadata, navigation history and preferences in local prototype state. Never fetch provider URLs. Provider branding must not recolor the application.

**Tech Stack:** Self-contained HTML fragment, JavaScript, Lucide, Playwright.

- [x] Create `nimbo-mobile-refined.html` in the thread visualization directory from the approved power-button shell. Leave earlier concepts intact.
- [x] Add subscription metadata parsing and an editable demo response: case-insensitive aliases, readable base64, provider name, account, announcement, logo, support/site, traffic/expiry, refresh interval, fallback/mirrors and informational technical headers. Use text escaping, safe URLs and logo fallbacks.
- [x] Add functional subscription switching, details, rename, refresh, delete confirmation, metadata presets, and local logo upload. Keep long metadata behind details rather than overloading home.
- [x] Add in-app round/compact button choice, appearance/monitoring/automation/subscription options and actual DNS/MTU/ping/routing controls. Preserve three-tab navigation and platform distinctions.
- [x] Test happy paths, malformed metadata, unavailable logo, missing/unlimited/expired limits, switching during connection, back navigation, keyboard controls and 320/360/736px light/dark layout. Render and inspect representative screenshots.
- [x] Deliver the interactive preview, explicitly preserving palette and independent Nimbo identity. Cloud icon exploration is separate and does not replace application assets.

## Verification

- Playwright: 54 light/dark layout cases across 320, 360 and 736 px; no JavaScript errors or provider network requests.
- Tested connection/cancellation, individual node and subscription switching, favorites, metadata aliases/base64, long/missing/unlimited/expired data, HTML escaping, unsafe link rejection, logo upload, rename, removal confirmation, DNS/MTU and persistent in-preview preferences.
- Visually inspected full light home/profile/appearance and dark Android home; source fragment is under 70 KB.
- Generated an independent cloud icon exploration; not installed or referenced by the app or the UI prototype.
