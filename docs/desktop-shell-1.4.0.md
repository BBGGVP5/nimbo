# Desktop shell 1.4.0-beta.1 (Phase 8)

`apps/desktop` is the new Rust-only desktop client: `eframe`/`egui` 0.37 on top of
`nimbo-desktop-core`, no Tauri, no WebView, no `wry`/`webkit2gtk`.

## Release gate

| Check | Result |
|---|---|
| `cargo test -p nimbo-desktop` | 54 passed (33 snapshot tests) |
| `cargo clippy --workspace --all-targets --exclude nimbo-installer -- -D warnings` | clean |
| `cargo build --release -p nimbo-desktop` | ok |
| `target/release/nimbo-desktop.exe` | 25.06 MB (limit 40 MB) |
| `cargo tree -p nimbo-desktop` | no `tauri`, no `wry`, no `webkit2gtk` |
| Manual smoke | window opens, 90-server subscription loads, connect/disconnect works, tray icon registered |

## Manual smoke detail

State was seeded into a scratch data directory (`NIMBO_DATA_DIR`) from the live
subscription so the smoke test did not touch the real profile:

- connect: `xray` spawned, SOCKS/HTTP listeners opened, Windows system proxy set
  to the Nimbo endpoints, `connected=true` persisted in `subscriptions.json`;
- disconnect: `xray` exits, system proxy disabled, `connected=false` persisted,
  rows fall back to `Подключить`;
- tray: `Nimbo` registered in the notification area and left-click raises the
  window.

Screenshots: `artifacts/desktop-1.4.0/smoke-connected.png` and
`artifacts/desktop-1.4.0/smoke-disconnected.png`.

One local caveat: this machine reserves TCP `10808-10831` (Hyper-V/WinNAT
exclusions), so the smoke run temporarily pointed `ProxyPorts` at `20808/20809`.
The shipped defaults are unchanged (`10808/10809/10810`); the patch was reverted
before the release build.

## Design parity

The egui shell reproduces the shipped desktop look: same gradients, palette,
manrope/golos typography, cards, switches, segmented controls and the seasonal
New Year layer. Reference captures of the shipped Tauri UI live in
`artifacts/desktop-design-reference/` (`old-dark-*.png`) so visual diffs stay
reviewable.

The shell is a fixed title bar + 225 px sidebar + workspace bar; each page is a
scrolling column with a shared header. Nine nav sections are visible (Home,
Profiles, Statistics, Routing, Modules, Applications, Notifications, Sync,
Settings), with `Servers` nested under Profiles and `About` under Settings.
Section-by-section status and the remaining deltas are tracked in
`docs/desktop-ui-parity.md`.

## Notes

- Assets (fonts, icons, new-year tokens) are compiled in; nothing is downloaded
  at runtime.
- `NIMBO_DATA_DIR` and `NIMBO_RESOURCE_DIR` override state/log and resource
  roots for tests and screenshots.
- Cross-cutting fixes landed with the shell: readable label colour on accent and
  green fills (`Palette::on`), a softer connected-row tint, and the server row
  button/state now follow the real connection state instead of the last active
  server name.
- Navigation entries are exposed to accessibility/UI automation
  (`Role::Button` + selected state).
