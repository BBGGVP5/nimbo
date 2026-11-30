# Desktop route inventory (1.4.0)

Old React routes (`apps/ui/src/App.tsx`) mapped to the Rust/egui shell.

| Old route | Rust equivalent | Primary action |
|---|---|---|
| `/` | Home | connect / disconnect, server picker |
| `/subscriptions` | Profiles | add, refresh, remove, home toggle |
| `/subscriptions/:url` | Servers | search, ping, connect |
| `/statistics` | Statistics › Traffic | range switch, reset totals |
| `/connections` | Statistics › Connections | refresh, live rows |
| `/tunnel-logs` | Statistics › Logs | refresh, clear log |
| `/routing` | Routing | activate profile, toggle ad blocking |
| `/routing/modules` | Modules | create, edit, toggle, delete |
| `/apps` | Applications | per-app toggle, import/export, sort |
| `/network-check` | Settings › Network check | run checks, ping servers |
| `/notifications` | Notifications | filter, dismiss, clear |
| `/sync` | Sync | pair, auto-sync, remove device |
| `/settings` | Settings | search, simple/advanced, detail pages |
| `/mihomo` | Profiles › Mihomo profiles | import file/URL, connect, remove |
| `/about` (utility) | About | news, version, copy ids |

Utility destinations keep their parent selected: Servers and Mihomo map to
Profiles, About maps to Settings; the workspace bar shows the parent trail.

Run `python tools/desktop/check-routes.py` to re-check the inventory against
`apps/ui/src/App.tsx` and `Screen::from_route`.

Live data: the status snapshot refreshes every second; Statistics traffic and
connections refresh every two seconds while the tab is open, and the log tab
re-reads the core/helper tails on the same cadence (plus the manual refresh).

## Dead-button audit

Every visible control pushes an `Action` that is handled in
`NimboApp::handle_action`:

- connect/disconnect, per-server connect and ping;
- subscription add/refresh/remove and home visibility;
- routing activate/delete/refresh, ad-blocking switch;
- module create/edit/save/delete/toggle;
- app rule toggle/remove/import/export/sort/mode;
- notification dismiss/clear and filter chips;
- sync pair/remove/auto-sync;
- settings patches, TUN install, core switch;
- update check, download and release-page open;
- network check run and latency ping;
- Mihomo import file/URL, connect, remove, TUN prepare;
- backup export/import, copy/open paths, retry actions.

Only the `Mihomo` profiles button in Profiles is conditional on the screen, not
on the selected core, so it stays discoverable before switching cores.

## Screenshots

`apps/desktop/tests/snapshots/desktop_shell_*.png` cover the nine sidebar
destinations; `desktop_mihomo_*`, `desktop_settings_network_check` and
`desktop_settings_updates` cover the detail routes.
